use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, File},
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    time::SystemTime,
};

pub(super) fn compact(n: i64) -> String {
    if n >= 1_000_000 {
        format!("{:.2}M", n as f64 / 1e6)
    } else if n >= 1000 {
        format!("{:.1}k", n as f64 / 1e3)
    } else {
        n.to_string()
    }
}
pub(super) fn hit(input: i64, cached: i64) -> String {
    if input <= 0 {
        "—".into()
    } else {
        format!("{:.1}%", 100.0 * cached as f64 / input as f64)
    }
}
#[derive(Default, Clone, Copy)]
struct Count {
    input: i64,
    cache: i64,
    output: i64,
    cost: f64,
    missing: bool,
}
impl Count {
    fn add(&mut self, x: Self) {
        self.cost += x.cost;
        self.missing |= x.missing;
        self.input = self.input.saturating_add(x.input);
        self.cache = self.cache.saturating_add(x.cache);
        self.output = self.output.saturating_add(x.output);
    }
    fn total(self) -> i64 {
        self.input.saturating_add(self.output)
    }
    fn info(self) -> String {
        format!(
            "{} tok  ↑{}  ↓{}  快取 {}{}",
            compact(self.total()),
            compact(self.input),
            compact(self.output),
            hit(self.input, self.cache),
            if self.missing || self.total() == 0 {
                String::new()
            } else {
                format!("  ≈${:.4}", self.cost)
            }
        )
    }
}
#[derive(Default)]
pub(super) struct Record {
    id: String,
    parent: String,
    agent: String,
    project: String,
    stamp: String,
    totals: Count,
    turns: BTreeMap<String, (String, Count)>,
    models: BTreeMap<String, Count>,
    tools: BTreeMap<String, usize>,
    events: Vec<String>,
}
// Only project metadata fields into the cache. Drop JSON, prompts and tool payloads per line.
fn field(v: &Value, key: &str) -> String {
    v[key]
        .as_str()
        .unwrap_or_default()
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(100)
        .collect()
}
type Prices = HashMap<String, [f64; 3]>;
fn prices() -> Option<Prices> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|home| home.join(".config")))?;
    let data = fs::read(config.join("codex-usage/rates.json")).ok()?;
    serde_json::from_slice(&data).ok()
}
fn read(path: &Path, prices: &Prices) -> Option<Record> {
    let mut record = Record::default();
    let mut ids = HashSet::new();
    let mut legacy = Count::default();
    let mut has_calls = false;
    for line in BufReader::new(File::open(path).ok()?)
        .lines()
        .map_while(Result::ok)
    {
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let p = &v["payload"];
        let stamp = field(&v, "timestamp");
        let time = stamp.get(5..16).unwrap_or("").replace('T', " ");
        record.stamp.clone_from(&stamp);
        match v["type"].as_str().unwrap_or_default() {
            "session_meta" if record.id.is_empty() => {
                record.id = field(p, "id");
                if record.id.is_empty() {
                    record.id = field(p, "session_id");
                }
                let spawn = &p["source"]["subagent"]["thread_spawn"];
                record.parent = field(spawn, "parent_thread_id");
                record.agent = field(spawn, "agent_nickname");
                record.project = Path::new(&field(p, "cwd"))
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
            }
            "token_usage_record" => {
                let response = field(p, "response_id");
                if !response.is_empty() && !ids.insert(response) {
                    continue;
                }
                let u = &p["usage"];
                let Some(input) = u["input_tokens"].as_i64() else {
                    continue;
                };
                let mut count = Count {
                    input: input.max(0),
                    cache: u["cached_input_tokens"].as_i64().unwrap_or_default(),
                    output: u["output_tokens"].as_i64().unwrap_or_default().max(0),
                    missing: true,
                    ..Count::default()
                };
                count.cache = count.cache.clamp(0, count.input);
                if let Some(p) = prices.get(&field(p, "model"))
                    && p.iter().all(|n| n.is_finite() && *n >= 0.0)
                {
                    count.cost = ((count.input - count.cache) as f64 * p[0]
                        + count.cache as f64 * p[1]
                        + count.output as f64 * p[2])
                        / 1e6;
                    count.missing = false;
                }
                has_calls = true;
                record.totals.add(count);
                let mut key = field(p, "root_turn_id");
                if key.is_empty() {
                    key = field(p, "turn_id");
                }
                if key.is_empty() {
                    key = stamp.clone();
                }
                let turn = record.turns.entry(key).or_insert((stamp, Count::default()));
                turn.1.add(count);
                record
                    .models
                    .entry(field(p, "model"))
                    .or_default()
                    .add(count);
            }
            "event_msg" if p["type"] == "token_count" => {
                let u = &p["info"]["total_token_usage"];
                if let Some(input) = u["input_tokens"].as_i64() {
                    legacy = Count {
                        input,
                        cache: u["cached_input_tokens"].as_i64().unwrap_or_default(),
                        output: u["output_tokens"].as_i64().unwrap_or_default().max(0),
                        missing: true,
                        ..Count::default()
                    };
                }
            }
            "response_item"
                if matches!(
                    p["type"].as_str(),
                    Some("function_call" | "custom_tool_call" | "web_search_call")
                ) =>
            {
                let mut name = field(p, "name");
                if name.is_empty() {
                    name = field(p, "type");
                }
                *record.tools.entry(name).or_default() += 1;
            }
            "event_msg"
                if matches!(
                    p["type"].as_str(),
                    Some("task_started" | "task_complete" | "turn_aborted" | "context_compacted")
                ) =>
            {
                record.events.push(format!("{time}  {}", field(p, "type")))
            }
            "compacted" => record.events.push(format!("{time}  compacted")),
            _ => {}
        }
    }
    if !has_calls {
        record.totals = legacy;
    }
    (!record.id.is_empty()).then_some(record)
}
pub(super) type Cache = HashMap<PathBuf, (SystemTime, u64, Record)>;
fn collect(dir: &Path, cache: &mut Cache, live: &mut HashSet<PathBuf>, prices: &Prices) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            collect(&path, cache, live, prices);
            continue;
        }
        if !kind.is_file() || path.extension().is_none_or(|e| e != "jsonl") {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        let Ok(modified) = meta.modified() else {
            continue;
        };
        live.insert(path.clone());
        if cache
            .get(&path)
            .is_some_and(|(m, n, _)| *m == modified && *n == meta.len())
        {
            continue;
        }
        if let Some(data) = read(&path, prices) {
            cache.insert(path, (modified, meta.len(), data));
        } else {
            cache.remove(&path);
        }
    }
}

pub(super) const TABS: [&str; 7] = ["總覽", "逐輪", "代理", "工具", "專案", "對話", "事件"];
pub(super) type Report = [Vec<String>; 7];
pub(super) fn scan(home: &Path, current: &str, cache: &mut Cache) -> Report {
    let prices = prices().unwrap_or_default();
    let mut live = HashSet::new();
    for dir in ["sessions", "archived_sessions"] {
        collect(&home.join(dir), cache, &mut live, &prices);
    }
    cache.retain(|path, _| live.contains(path));
    let mut records: HashMap<&str, &Record> = HashMap::new();
    for (_, _, r) in cache.values() {
        if records
            .get(r.id.as_str())
            .is_none_or(|old| old.stamp < r.stamp)
        {
            records.insert(&r.id, r);
        }
    }
    let mut family = HashSet::new();
    if !current.is_empty() {
        family.insert(current);
    }
    loop {
        let before = family.len();
        for r in records.values() {
            if family.contains(r.parent.as_str()) {
                family.insert(&r.id);
            }
        }
        if before == family.len() {
            break;
        }
    }
    let mut pages: Report = Default::default();
    let mut projects: BTreeMap<&str, Count> = BTreeMap::new();
    let mut tools: BTreeMap<&str, usize> = BTreeMap::new();
    let mut turns: BTreeMap<&str, (&str, Count)> = BTreeMap::new();
    let mut models: BTreeMap<&str, Count> = BTreeMap::new();
    let mut sessions: Vec<_> = records.values().copied().collect();
    sessions.sort_by(|a, b| b.stamp.cmp(&a.stamp));
    let mut total = Count::default();
    let mut events = Vec::new();
    for r in sessions {
        let short = r.id.get(r.id.len().saturating_sub(8)..).unwrap_or("");
        projects.entry(&r.project).or_default().add(r.totals);
        pages[5].push(format!(
            "{}  {} · {short}  {}",
            r.stamp.get(..16).unwrap_or("").replace('T', " "),
            r.project,
            r.totals.info()
        ));
        if !family.contains(r.id.as_str()) {
            continue;
        }
        total.add(r.totals);
        let agent = if r.id == current {
            "主代理"
        } else if r.agent.is_empty() {
            "子代理"
        } else {
            &r.agent
        };
        pages[2].push(format!("{agent} · {short}  {}", r.totals.info()));
        for (model, t) in &r.models {
            models.entry(model).or_default().add(*t);
        }
        for (key, (when, t)) in &r.turns {
            let turn = turns.entry(key).or_insert((when, Count::default()));
            turn.0 = turn.0.min(when);
            turn.1.add(*t);
        }
        for (name, count) in &r.tools {
            *tools.entry(name).or_default() += count;
        }
        for event in &r.events {
            events.push(format!("{event}  {agent}"));
        }
    }
    if !pages[2].is_empty() {
        pages[0].push(format!("代理合計 · {}  {}", pages[2].len(), total.info()));
    }
    let mut ordered: Vec<_> = turns.into_values().collect();
    ordered.sort_by_key(|t| t.0);
    let peak = ordered
        .iter()
        .enumerate()
        .max_by_key(|(_, (_, t))| t.total())
        .map(|(i, _)| i);
    if ordered.iter().all(|(_, t)| !t.missing)
        && let Some((i, (_, t))) = ordered
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.1.cost.total_cmp(&b.1.1.cost))
    {
        pages[0].push(format!("費用最高  #{}  ≈${:.4}（自訂單價）", i + 1, t.cost));
    }
    for (i, (at, t)) in ordered.into_iter().enumerate().rev() {
        let label = format!(
            "#{}  {} UTC  {}",
            i + 1,
            at.get(5..16).unwrap_or("").replace('T', " "),
            t.info()
        );
        if Some(i) == peak {
            pages[0].push(format!("用量最高  {label}"));
            pages[1].push(format!("★ {label}"));
        } else {
            pages[1].push(format!("  {label}"));
        }
    }
    for (model, t) in models {
        pages[0].push(format!("{model}  {}", t.info()));
    }
    let mut tools: Vec<_> = tools.into_iter().collect();
    tools.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    pages[3] = tools
        .into_iter()
        .map(|(name, n)| format!("{n:>5} × {name}"))
        .collect();
    let mut projects: Vec<_> = projects.into_iter().collect();
    projects.sort_by_key(|(_, t)| std::cmp::Reverse(t.total()));
    pages[4] = projects
        .into_iter()
        .map(|(name, t)| format!("{name}  {}", t.info()))
        .collect();
    events.sort();
    events.reverse();
    pages[6] = events;
    pages
}

#[cfg(test)]
mod tests {
    use super::*;
    const MAIN: &str = r#"{"timestamp":"2026-12-01T00:00:00Z","type":"session_meta","payload":{"id":"main","cwd":"/private/app"}}
{"timestamp":"2026-12-01T00:01:00Z","type":"token_usage_record","payload":{"response_id":"one","model":"x","turn_id":"a","usage":{"input_tokens":100,"cached_input_tokens":80,"output_tokens":10,"reasoning_output_tokens":5}}}
{"timestamp":"2026-12-01T00:01:00Z","type":"token_usage_record","payload":{"response_id":"one","model":"x","turn_id":"a","usage":{"input_tokens":100,"cached_input_tokens":80,"output_tokens":10}}}
{"timestamp":"2026-12-01T00:02:00Z","type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":9000}}}}
{"timestamp":"2026-12-01T00:03:00Z","type":"response_item","payload":{"type":"function_call","name":"shell","arguments":"PRIVATE"}}
{"unfinished":"#;
    #[test]
    fn cache_and_fork_inheritance_are_not_double_counted() {
        let file = tempfile::NamedTempFile::new().unwrap();
        fs::write(file.path(), MAIN).unwrap();
        let record = read(file.path(), &Prices::from([("x".into(), [10., 1., 20.])])).unwrap();
        assert_eq!(record.totals.total(), 110);
        assert!((record.totals.cost - 0.00048).abs() < 1e-12);
        assert_eq!(record.tools["shell"], 1);
        assert_eq!(hit(100, 80), "80.0%");
    }
    #[test]
    fn descendants_group_by_turn_and_archived_copy_is_counted_once() {
        let root = tempfile::tempdir().unwrap();
        for dir in ["sessions", "archived_sessions"] {
            let dir = root.path().join(dir);
            fs::create_dir(&dir).unwrap();
            fs::write(dir.join("main.jsonl"), MAIN).unwrap();
        }
        let child = root.path().join("sessions/child.jsonl");
        fs::write(&child,r#"{"type":"session_meta","payload":{"id":"child","source":{"subagent":{"thread_spawn":{"parent_thread_id":"main","agent_nickname":"helper"}}}}}
{"timestamp":"2026-12-01T00:01:20Z","type":"token_usage_record","payload":{"turn_id":"b","root_turn_id":"a","usage":{"input_tokens":9,"output_tokens":1}}}"#).unwrap();
        let mut cache = Cache::new();
        let pages = scan(root.path(), "main", &mut cache);
        assert_eq!(pages.len(), TABS.len());
        assert_eq!(pages[1].len(), 1);
        assert!(pages[1][0].contains("120 tok"));
        assert_eq!(pages[2].len(), 2);
        assert_eq!(pages[5].len(), 2);
        assert!(!format!("{pages:?}").contains("PRIVATE"));
        fs::remove_file(child).unwrap();
        let pages = scan(root.path(), "main", &mut cache);
        assert!(pages[1][0].contains("110 tok"));
        assert!(scan(root.path(), "unrelated", &mut cache)[2].is_empty());
    }
    #[test]
    fn missing_price_never_reports_a_partial_bill() {
        let mut total = Count {
            cost: 9.,
            ..Count::default()
        };
        total.add(Count {
            input: 1,
            missing: true,
            ..Count::default()
        });
        assert!(!total.info().contains('$'));
        assert_eq!(hit(0, 0), "—");
    }
}
