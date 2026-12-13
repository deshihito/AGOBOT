//! 交流グラフの指標計算（純関数・表示時にギルドのグラフからその場で計算）。
//!
//! 入力は辺辞書 ``{発信者ID: {相手ID: 回数}}``（int キー）。保存形式
//! （store.py）からは独立させ、既知の小グラフで単体テストできるようにする。
//!
//! 判断メモ:
//! - PageRank は重み付き（辺の回数を遷移確率へ反映する）。damping 0.85。
//! - 媒介中心性は Brandes 法・**重みなし**・有向。重み付き最短路は「よく
//!   絡む相手ほど遠い」という逆向きの解釈になりやすいため、関係の有無
//!   だけで媒介性を測る。ノード数が ``BETWEENNESS_MAX_NODES`` を超える
//!   ギルドでは計算せず None を返し、表示側で「—」に落とす（負荷ガード）。
//! - クラスタは無向化した弱連結成分を規模順に C1, C2, … とラベルする。

use std::collections::HashMap;

use std::collections::HashSet;

use serde_json::Value;

fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
}
#[derive(Debug, Clone)]
struct __XlateExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateExc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.msg)
    }
}
fn __xlate_install_exc_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(std::boxed::Box::new(move |info| {
            if info.payload().is::<__XlateExc>() {
                return;
            }
            prev(info);
        }));
    });
}
fn __xlate_raise(kind: &str, msg: String) -> ! {
    __xlate_install_exc_hook();
    std::panic::panic_any(__XlateExc {
        kind: kind.to_string(),
        msg,
    })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => {
            Some("UnicodeError")
        }
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded"
        | "LoginFailure"
        | "ConnectionClosed"
        | "PrivilegedIntentsRequired"
        | "InvalidData" => Some("ClientException"),
        "ExtensionFailed"
        | "ExtensionNotFound"
        | "NoEntryPointError"
        | "ExtensionAlreadyLoaded"
        | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => {
            Some("ClientError")
        }
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError"
        | "ConnectionAbortedError"
        | "ConnectionRefusedError"
        | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning" | "Error" => {
            Some("Exception")
        }
        "EvalError" | "RangeError" | "URIError" => Some("Error"),
        "Exception" | "SystemExit" | "KeyboardInterrupt" | "GeneratorExit" => Some("BaseException"),
        _ => None,
    }
}
fn __xlate_exc_matches(exc: &__XlateExc, expected: &str) -> bool {
    if expected.is_empty() {
        return true;
    }
    expected.split('|').any(|target| {
        if target == "BaseException" || exc.kind.split('|').any(|k| k == target) {
            return true;
        }
        let target = target.rsplit('.').next().unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" {
                "OSError"
            } else {
                cur
            };
            if cur_norm == target_norm {
                return true;
            }
            match __xlate_exc_parent(cur) {
                Some(parent) => cur = parent,
                None => return false,
            }
        }
    })
}
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
}
fn __xlate_fmt_f64(__v: f64) -> String {
    if __v.is_nan() {
        return "nan".to_string();
    }
    if __v.is_infinite() {
        return if __v.is_sign_negative() {
            "-inf".to_string()
        } else {
            "inf".to_string()
        };
    }
    if __v == 0.0 {
        return if __v.is_sign_negative() {
            "-0.0".to_string()
        } else {
            "0.0".to_string()
        };
    }
    let __abs = __v.abs();
    if __abs >= 1e16 || __abs < 1e-4 {
        let __raw = format!("{:e}", __v);
        if let Some((__mant, __exp_str)) = __raw.split_once('e') {
            let __exp: i32 = __exp_str.parse().unwrap_or(0);
            let __sign = if __exp < 0 { '-' } else { '+' };
            let __exp_abs = __exp.abs();
            return if __exp_abs < 10 {
                format!("{}e{}0{}", __mant, __sign, __exp_abs)
            } else {
                format!("{}e{}{}", __mant, __sign, __exp_abs)
            };
        }
        return __raw;
    }
    let __s = format!("{}", __v);
    if !__s.contains('.') && !__s.contains('e') {
        format!("{}.0", __s)
    } else {
        __s
    }
}

// from __future__ import annotations (compile-time only)

// import collections (mapped)

// import dataclasses (mapped)

pub const DAMPING: f64 = 0.85;

pub const BETWEENNESS_MAX_NODES: i64 = 2000;

pub fn nodes_of(edges: HashMap<i64, HashMap<i64, i64>>) -> HashSet<i64> {
    let mut nodes: HashSet<i64> = (edges)
        .keys()
        .cloned()
        .collect::<Vec<_>>()
        .into_iter()
        .copied()
        .collect::<std::collections::HashSet<_>>();
    for outs in edges.values().cloned().collect::<Vec<_>>() {
        nodes.extend(outs.iter().cloned());
    }
    nodes
}

pub fn out_total(edges: HashMap<i64, HashMap<i64, i64>>, user_id: i64) -> i64 {
    edges
        .get(&user_id)
        .cloned()
        .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect()))
        .values()
        .into_iter()
        .sum::<i64>()
}

pub fn in_total(edges: HashMap<i64, HashMap<i64, i64>>, user_id: i64) -> i64 {
    edges
        .values()
        .cloned()
        .collect::<Vec<_>>()
        .iter()
        .map(|outs| outs.get(&user_id).cloned().unwrap_or(0))
        .sum::<i64>()
}

pub fn pagerank(
    edges: HashMap<i64, HashMap<i64, i64>>,
    damping: f64,
    tol: f64,
    max_iter: i64,
) -> HashMap<i64, f64> {
    let mut nodes = {
        let mut __v = nodes_of(edges).iter().cloned().collect::<Vec<_>>();
        __v.sort();
        if false {
            __v.reverse();
        }
        __v
    };
    let mut n = ((nodes).len() as i64);
    if n == 0 {
        return HashMap::new();
    }
    let mut out_weight = nodes
        .iter()
        .map(|u| {
            (
                (*u),
                edges
                    .get(&(*u))
                    .cloned()
                    .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect()))
                    .values()
                    .into_iter()
                    .sum::<i64>(),
            )
        })
        .collect::<std::collections::HashMap<_, _>>();
    let mut rank = nodes
        .iter()
        .map(|u| ((*u), __truediv(1.0, (n as f64))))
        .collect::<std::collections::HashMap<_, _>>();
    let mut base = __truediv(1.0 - damping, (n as f64));
    for _ in 0..max_iter {
        let mut dangling = nodes
            .iter()
            .filter(|u| out_weight[(**u) as usize] == 0)
            .map(|u| {
                rank.get(&(*u))
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", (*u))))
                    .clone()
            })
            .sum::<i64>();
        let mut new = nodes
            .iter()
            .map(|v| ((*v), base + __truediv(damping * dangling, (n as f64))))
            .collect::<std::collections::HashMap<_, _>>();
        for u in nodes {
            let mut weight = out_weight[u as usize];
            if weight == 0 {
                continue;
            }
            let mut share = __truediv(
                damping
                    * rank
                        .get(&u)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", u)))
                        .clone(),
                (weight as f64),
            );
            for (v, w) in edges
                .get(&u)
                .cloned()
                .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect()))
                .iter()
            {
                new.get(&v)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", v)))
                    .clone() += share * w;
            }
        }
        let mut delta = nodes
            .iter()
            .map(|v| {
                (new.get(&(*v))
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", (*v))))
                    .clone()
                    - rank
                        .get(&(*v))
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", (*v))))
                        .clone())
                .abs()
            })
            .sum::<i64>();
        rank = new;
        if delta < tol {
            break;
        }
    }
    rank
}

pub fn betweenness(
    edges: HashMap<i64, HashMap<i64, i64>>,
    max_nodes: i64,
) -> Option<HashMap<i64, f64>> {
    let mut nodes = nodes_of(edges);
    if ((nodes).len() as i64) > max_nodes {
        return { None };
    }
    let mut adjacency = nodes
        .iter()
        .map(|u| {
            ((*u), {
                let mut __v = edges
                    .get(&(*u))
                    .cloned()
                    .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect()))
                    .clone();
                __v.sort();
                if false {
                    __v.reverse();
                }
                __v
            })
        })
        .collect::<std::collections::HashMap<_, _>>();
    let mut centrality = nodes
        .iter()
        .map(|v| ((*v), 0.0))
        .collect::<std::collections::HashMap<_, _>>();
    for s in {
        let mut __v = nodes.iter().cloned().collect::<Vec<_>>();
        __v.sort();
        if false {
            __v.reverse();
        }
        __v
    } {
        let mut stack: Vec<i64> = Vec::<i64>::new();
        let mut predecessors: HashMap<i64, Vec<i64>> = nodes
            .iter()
            .map(|w| ((*w), vec![]))
            .collect::<std::collections::HashMap<_, _>>(
        );
        let mut sigma = nodes
            .iter()
            .cloned()
            .map(|__k| (__k.clone(), (0).clone()))
            .collect::<std::collections::HashMap<i64, i64>>();
        sigma.insert(s, 1);
        let mut dist = nodes
            .iter()
            .cloned()
            .map(|__k| (__k.clone(), (-1).clone()))
            .collect::<std::collections::HashMap<i64, i64>>();
        dist.insert(s, 0);
        let mut queue = deque(vec![s]);
        while queue {
            let mut v = queue.popleft();
            stack.push(v);
            for w in adjacency.get(v, ()) {
                if dist
                    .get(&w)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", w)))
                    .clone()
                    < 0
                {
                    queue.push(w);
                    dist.insert(
                        w,
                        dist.get(&v)
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", v)))
                            .clone()
                            + 1,
                    );
                }
                if dist
                    .get(&w)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", w)))
                    .clone()
                    == dist
                        .get(&v)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", v)))
                        .clone()
                        + 1
                {
                    sigma
                        .get(&w)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", w)))
                        .clone() += sigma
                        .get(&v)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", v)))
                        .clone();
                    predecessors
                        .get(&w)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", w)))
                        .clone()
                        .push(v);
                }
            }
        }
        let mut delta = nodes
            .iter()
            .cloned()
            .map(|__k| (__k.clone(), (0.0).clone()))
            .collect::<std::collections::HashMap<i64, f64>>();
        while !(stack).is_empty() {
            let mut w = stack.pop().unwrap();
            for v in predecessors
                .get(&w)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", w)))
                .clone()
            {
                delta
                    .get(&v)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", v)))
                    .clone() += __truediv(
                    (sigma
                        .get(&v)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", v)))
                        .clone() as f64),
                    (sigma
                        .get(&w)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", w)))
                        .clone() as f64),
                ) * (1.0
                    + delta
                        .get(&w)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", w)))
                        .clone());
            }
            if w != s {
                centrality
                    .get(&w)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", w)))
                    .clone() += delta
                    .get(&w)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", w)))
                    .clone();
            }
        }
    }
    let mut n = ((nodes).len() as i64);
    if n > 2 {
        let mut scale = __truediv(1.0, ((n - 1) * (n - 2) as f64));
        centrality = centrality
            .iter()
            .map(|(__k, __v)| (__k.clone(), __v.clone()))
            .collect::<Vec<_>>()
            .iter()
            .filter_map(|__comp_item| {
                let (v, c) = __comp_item.clone();
                Some((v, c * scale))
            })
            .collect::<std::collections::HashMap<_, _>>();
    }
    Some(centrality)
}

pub fn components(edges: HashMap<i64, HashMap<i64, i64>>) -> HashMap<i64, (String, i64)> {
    let mut undirected: HashMap<i64, HashSet<i64>> = HashMap::new();
    for (src, outs) in edges.iter() {
        undirected
            .entry(src)
            .or_insert({
                let __src: HashSet<Value> = (std::collections::HashSet::new());
                __src
                    .into_iter()
                    .map(|__x| (__x).as_i64().unwrap())
                    .collect::<HashSet<i64>>()
            })
            .clone();
        for dst in (outs).keys().cloned().collect::<Vec<_>>().into_iter() {
            undirected
                .entry(dst)
                .or_insert({
                    let __src: HashSet<Value> = (std::collections::HashSet::new());
                    __src
                        .into_iter()
                        .map(|__x| (__x).as_i64().unwrap())
                        .collect::<HashSet<i64>>()
                })
                .clone();
            {
                undirected
                    .get(&src)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", src)))
                    .clone()
                    .insert(dst);
            };
            {
                undirected
                    .get(&dst)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", dst)))
                    .clone()
                    .insert(src);
            };
        }
    }
    let mut seen: HashSet<i64> = {
        let __src: HashSet<Value> = (std::collections::HashSet::new());
        __src
            .into_iter()
            .map(|__x| (__x).as_i64().unwrap())
            .collect::<HashSet<i64>>()
    };
    let mut groups: Vec<HashSet<i64>> = Vec::<HashSet<i64>>::new();
    for start in {
        let mut __v = undirected.clone();
        __v.sort();
        if false {
            __v.reverse();
        }
        __v
    } {
        if seen.contains(&start) {
            continue;
        }
        let mut group: HashSet<i64> = {
            let __src: HashSet<Value> = (std::collections::HashSet::new());
            __src
                .into_iter()
                .map(|__x| (__x).as_i64().unwrap())
                .collect::<HashSet<i64>>()
        };
        let mut stack = vec![start];
        {
            seen.insert(start);
        };
        while !(stack).is_empty() {
            let mut current = stack.pop().unwrap();
            {
                group.insert(current);
            };
            for neighbor in undirected
                .get(&current)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", current)))
                .clone()
                .iter()
                .cloned()
            {
                if !seen.contains(&neighbor) {
                    {
                        seen.insert(neighbor);
                    };
                    stack.push(neighbor);
                }
            }
        }
        groups.push(group.clone());
    }
    groups.sort_by_cached_key(|g| {
        (
            -((*g).len() as i64),
            (*g).iter()
                .cloned()
                .reduce(|__a: i64, __b: i64| {
                    if __b.partial_cmp(&__a) == Some(std::cmp::Ordering::Less) {
                        __b
                    } else {
                        __a
                    }
                })
                .unwrap_or_else(|| {
                    __xlate_raise("ValueError", "min() arg is an empty sequence".to_string())
                }),
        )
    });
    let mut result: HashMap<i64, (String, i64)> = HashMap::new();
    for (index, group) in groups
        .iter()
        .cloned()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 1, __x))
    {
        for user_id in group.iter().cloned() {
            result.insert(user_id, (format!("C{}", index), ((group).len() as i64)));
        }
    }
    result
}

pub fn top_partners(
    edges: HashMap<i64, HashMap<i64, i64>>,
    user_id: i64,
    limit: i64,
) -> Vec<(i64, i64, i64)> {
    let mut partners: HashMap<i64, Vec<i64>> = HashMap::new();
    for (other, sent) in edges
        .get(&user_id)
        .cloned()
        .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect()))
        .iter()
    {
        if other != user_id {
            partners.entry(other).or_insert(vec![0, 0]).clone()[0 as usize] = sent;
        }
    }
    for (other, outs) in edges.iter() {
        if other == user_id {
            continue;
        }
        let mut received = outs.get(&user_id).cloned().unwrap_or(0);
        if (received != 0) {
            partners.entry(other).or_insert(vec![0, 0]).clone()[1 as usize] = received;
        }
    }
    let mut rows = partners
        .iter()
        .map(|(__k, __v)| (__k.clone(), __v.clone()))
        .collect::<Vec<_>>()
        .iter()
        .filter_map(|__comp_item| {
            let (other, counts) = __comp_item.clone();
            Some((
                other,
                __xlate_index(&counts, 0 as i64),
                __xlate_index(&counts, 1 as i64),
            ))
        })
        .collect::<Vec<_>>();
    rows.sort();
    todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported")
}

pub fn peak_hours(hist: Option<Vec<i64>>, limit: i64) -> Vec<i64> {
    let mut indexed = {
        let __v = (hist).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            {
                let __src: Vec<i64> = (__v.unwrap());
                __src
                    .into_iter()
                    .map(|__x| serde_json::to_value(&(__x)).unwrap())
                    .collect::<Vec<Value>>()
            }
        } else {
            {
                let __src: Vec<String> = (vec![]);
                __src
                    .into_iter()
                    .map(|__x| serde_json::to_value(&(__x)).unwrap())
                    .collect::<Vec<Value>>()
            }
        }
    }
    .iter()
    .enumerate()
    .map(|(__i, __x)| (__i as i64 + 0, __x.clone()))
    .collect::<Vec<_>>()
    .iter()
    .filter_map(|__comp_item| {
        let (hour, count) = __comp_item.clone();
        if count > 0 {
            Some((count, hour))
        } else {
            None
        }
    })
    .collect::<Vec<_>>();
    indexed.sort();
    todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported").into_iter().filter_map(|__comp_item| { let (_count, hour) = __comp_item.clone(); Some(hour) }).collect::<Vec<_>>()
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct PersonMetrics {
    pub sent: i64,
    pub received: i64,
    pub pagerank: f64,
    pub betweenness: Option<f64>,
    pub cluster_label: Option<String>,
    pub cluster_size: i64,
    pub partners: Vec<(i64, i64, i64)>,
}
impl std::fmt::Display for PersonMetrics {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "PersonMetrics(")?;
        write!(__f, "sent={}", self.sent)?;
        write!(__f, ", ")?;
        write!(__f, "received={}", self.received)?;
        write!(__f, ", ")?;
        write!(__f, "pagerank={}", __xlate_fmt_f64(self.pagerank))?;
        write!(__f, ", ")?;
        write!(__f, "betweenness={:?}", self.betweenness)?;
        write!(__f, ", ")?;
        write!(__f, "cluster_label={:?}", self.cluster_label)?;
        write!(__f, ", ")?;
        write!(__f, "cluster_size={}", self.cluster_size)?;
        write!(__f, ", ")?;
        write!(__f, "partners={:?}", self.partners)?;
        write!(__f, ")")
    }
}
impl PersonMetrics {
    pub fn __xlate_placeholder() -> Self {
        Self {
            sent: 0i64,
            received: 0i64,
            pagerank: 0.0f64,
            betweenness: None,
            cluster_label: None,
            cluster_size: 0i64,
            partners: Vec::new(),
        }
    }
    pub fn new(
        sent: i64,
        received: i64,
        pagerank: f64,
        betweenness: Option<f64>,
        cluster_label: Option<String>,
        cluster_size: i64,
        partners: Vec<(i64, i64, i64)>,
    ) -> Self {
        Self {
            sent,
            received,
            pagerank,
            betweenness,
            cluster_label,
            cluster_size,
            partners,
        }
    }
}

pub fn analyze(edges: HashMap<i64, HashMap<i64, i64>>, user_id: i64) -> PersonMetrics {
    let mut ranks = pagerank(edges, 0.85, 0.000001, 100);
    let mut centrality = betweenness(edges, 2000);
    let mut clusters = components(edges);
    let (mut label, mut size) = clusters
        .get(&user_id)
        .cloned()
        .map(|__v| {
            let __t = (__v);
            (Some(__t.0), __t.1)
        })
        .unwrap_or({
            let __t = (((), 0));
            (
                {
                    let _ = (__t.0);
                    None
                },
                __t.1,
            )
        });
    PersonMetrics::new(
        out_total(edges, user_id),
        in_total(edges, user_id),
        ranks.get(&user_id).cloned().unwrap_or(0.0),
        if centrality.is_some() {
            Some(
                centrality
                    .clone()
                    .unwrap()
                    .get(&user_id)
                    .cloned()
                    .unwrap_or(0.0),
            )
        } else {
            {
                let _ = (());
                None
            }
        },
        label,
        size,
        top_partners(edges, user_id, 6),
    )
}

fn main() {}
