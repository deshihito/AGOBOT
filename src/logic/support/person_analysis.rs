//! 交流グラフの指標計算（純関数・表示時にギルドのグラフからその場で計算）。
//! 元: core/support/person_analysis/metrics.py
//!
//! 入力は辺辞書 {発信者ID: {相手ID: 回数}}。保存形式（store）からは独立。
//!
//! 判断メモ（Python 版の docstring より）:
//! - PageRank は重み付き（辺の回数を遷移確率へ反映する）。damping 0.85。
//! - 媒介中心性は Brandes 法・重みなし・有向。ノード数が
//!   BETWEENNESS_MAX_NODES を超える場合は計算せず None を返す。
//! - クラスタは無向化した弱連結成分を規模順に C1, C2, … とラベルする。
//!
//! Python 版との差分: 辺の走査順が Python の dict 挿入順ではなく ID 順
//! （BTreeMap）のため、PageRank の浮動小数点の丸めが僅かに異なり得る
//! （収束判定 tol の範囲内）。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const DAMPING: f64 = 0.85;
pub const BETWEENNESS_MAX_NODES: usize = 2000;

/// 交流グラフの辺 {発信者ID: {相手ID: 回数}}。
pub type Edges = BTreeMap<u64, BTreeMap<u64, i64>>;

pub fn nodes_of(edges: &Edges) -> BTreeSet<u64> {
    let mut nodes: BTreeSet<u64> = edges.keys().copied().collect();
    for outs in edges.values() {
        nodes.extend(outs.keys().copied());
    }
    nodes
}

/// 送った（全期間）= 対象者の外向き辺の合計。
pub fn out_total(edges: &Edges, user_id: u64) -> i64 {
    edges.get(&user_id).map(|o| o.values().sum()).unwrap_or(0)
}

/// 受け取った（全期間）= 対象者への内向き辺の合計。
pub fn in_total(edges: &Edges, user_id: u64) -> i64 {
    edges
        .values()
        .map(|outs| outs.get(&user_id).copied().unwrap_or(0))
        .sum()
}

/// 重み付き PageRank（既定パラメータ）。
pub fn pagerank(edges: &Edges) -> BTreeMap<u64, f64> {
    pagerank_with(edges, DAMPING, 1e-6, 100)
}

/// 重み付き PageRank。反復は辺走査のみで収束させる。
pub fn pagerank_with(edges: &Edges, damping: f64, tol: f64, max_iter: usize) -> BTreeMap<u64, f64> {
    let nodes: Vec<u64> = nodes_of(edges).into_iter().collect();
    let n = nodes.len();
    if n == 0 {
        return BTreeMap::new();
    }
    let out_weight: BTreeMap<u64, i64> = nodes
        .iter()
        .map(|u| (*u, edges.get(u).map(|o| o.values().sum()).unwrap_or(0)))
        .collect();
    let mut rank: BTreeMap<u64, f64> = nodes.iter().map(|u| (*u, 1.0 / n as f64)).collect();
    let base = (1.0 - damping) / n as f64;
    for _ in 0..max_iter {
        let dangling: f64 = nodes
            .iter()
            .filter(|u| out_weight[u] == 0)
            .map(|u| rank[u])
            .sum();
        let mut new: BTreeMap<u64, f64> = nodes
            .iter()
            .map(|v| (*v, base + damping * dangling / n as f64))
            .collect();
        for u in &nodes {
            let weight = out_weight[u];
            if weight == 0 {
                continue;
            }
            let share = damping * rank[u] / weight as f64;
            if let Some(outs) = edges.get(u) {
                for (v, w) in outs {
                    *new.get_mut(v).unwrap() += share * *w as f64;
                }
            }
        }
        let delta: f64 = nodes.iter().map(|v| (new[v] - rank[v]).abs()).sum();
        rank = new;
        if delta < tol {
            break;
        }
    }
    rank
}

/// 媒介中心性（既定の上限）。
pub fn betweenness(edges: &Edges) -> Option<BTreeMap<u64, f64>> {
    betweenness_with_max(edges, BETWEENNESS_MAX_NODES)
}

/// 媒介中心性（Brandes・重みなし・有向、(n-1)(n-2) で正規化）。
///
/// ノード数が上限を超える場合は None（表示側で「—」にする）。
pub fn betweenness_with_max(edges: &Edges, max_nodes: usize) -> Option<BTreeMap<u64, f64>> {
    let nodes = nodes_of(edges);
    if nodes.len() > max_nodes {
        return None;
    }
    let adjacency: BTreeMap<u64, Vec<u64>> = nodes
        .iter()
        .map(|u| {
            (
                *u,
                edges
                    .get(u)
                    .map(|outs| outs.keys().copied().collect())
                    .unwrap_or_default(),
            )
        })
        .collect();
    let mut centrality: BTreeMap<u64, f64> = nodes.iter().map(|v| (*v, 0.0)).collect();
    for s in &nodes {
        let mut stack: Vec<u64> = Vec::new();
        let mut predecessors: BTreeMap<u64, Vec<u64>> =
            nodes.iter().map(|w| (*w, Vec::new())).collect();
        let mut sigma: BTreeMap<u64, u64> = nodes.iter().map(|w| (*w, 0)).collect();
        sigma.insert(*s, 1);
        let mut dist: BTreeMap<u64, i64> = nodes.iter().map(|w| (*w, -1)).collect();
        dist.insert(*s, 0);
        let mut queue: VecDeque<u64> = VecDeque::from([*s]);
        while let Some(v) = queue.pop_front() {
            stack.push(v);
            for w in &adjacency[&v] {
                if dist[w] < 0 {
                    queue.push_back(*w);
                    dist.insert(*w, dist[&v] + 1);
                }
                if dist[w] == dist[&v] + 1 {
                    sigma.insert(*w, sigma[w] + sigma[&v]);
                    predecessors.get_mut(w).unwrap().push(v);
                }
            }
        }
        let mut delta: BTreeMap<u64, f64> = nodes.iter().map(|w| (*w, 0.0)).collect();
        while let Some(w) = stack.pop() {
            for v in &predecessors[&w] {
                delta.insert(
                    *v,
                    delta[v] + (sigma[v] as f64 / sigma[&w] as f64) * (1.0 + delta[&w]),
                );
            }
            if w != *s {
                *centrality.get_mut(&w).unwrap() += delta[&w];
            }
        }
    }
    let n = nodes.len();
    if n > 2 {
        let scale = 1.0 / ((n - 1) * (n - 2)) as f64;
        for value in centrality.values_mut() {
            *value *= scale;
        }
    }
    Some(centrality)
}

/// 弱連結成分を規模順に C1, C2, … とラベルし {user: (ラベル, 人数)} を返す。
pub fn components(edges: &Edges) -> BTreeMap<u64, (String, usize)> {
    let mut undirected: BTreeMap<u64, BTreeSet<u64>> = BTreeMap::new();
    for (src, outs) in edges {
        undirected.entry(*src).or_default();
        for dst in outs.keys() {
            undirected.entry(*dst).or_default();
            undirected.get_mut(src).unwrap().insert(*dst);
            undirected.get_mut(dst).unwrap().insert(*src);
        }
    }
    let mut seen: BTreeSet<u64> = BTreeSet::new();
    let mut groups: Vec<BTreeSet<u64>> = Vec::new();
    for start in undirected.keys() {
        if seen.contains(start) {
            continue;
        }
        let mut group: BTreeSet<u64> = BTreeSet::new();
        let mut stack = vec![*start];
        seen.insert(*start);
        while let Some(current) = stack.pop() {
            group.insert(current);
            for neighbor in &undirected[&current] {
                if !seen.contains(neighbor) {
                    seen.insert(*neighbor);
                    stack.push(*neighbor);
                }
            }
        }
        groups.push(group);
    }
    groups.sort_by(|a, b| {
        b.len()
            .cmp(&a.len())
            .then_with(|| a.iter().next().cmp(&b.iter().next()))
    });
    let mut result = BTreeMap::new();
    for (index, group) in groups.into_iter().enumerate() {
        let label = format!("C{}", index + 1);
        let size = group.len();
        for user_id in group {
            result.insert(user_id, (label.clone(), size));
        }
    }
    result
}

/// よく絡む相手を [(相手ID, 送った, 受けた), ...] で返す（既定 limit=6）。
pub fn top_partners(edges: &Edges, user_id: u64) -> Vec<(u64, i64, i64)> {
    top_partners_with_limit(edges, user_id, 6)
}

/// 双方向合計の多い順、同数なら送った数が多い順、最後は ID 順で安定させる。
pub fn top_partners_with_limit(edges: &Edges, user_id: u64, limit: usize) -> Vec<(u64, i64, i64)> {
    let mut partners: BTreeMap<u64, [i64; 2]> = BTreeMap::new();
    if let Some(outs) = edges.get(&user_id) {
        for (other, sent) in outs {
            if *other != user_id {
                partners.entry(*other).or_default()[0] = *sent;
            }
        }
    }
    for (other, outs) in edges {
        if *other == user_id {
            continue;
        }
        let received = outs.get(&user_id).copied().unwrap_or(0);
        if received != 0 {
            partners.entry(*other).or_default()[1] = received;
        }
    }
    let mut rows: Vec<(u64, i64, i64)> = partners
        .into_iter()
        .map(|(other, counts)| (other, counts[0], counts[1]))
        .collect();
    rows.sort_by(|a, b| {
        (b.1 + b.2)
            .cmp(&(a.1 + a.2))
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.0.cmp(&b.0))
    });
    rows.truncate(limit);
    rows
}

/// ヒストグラムから発言の多い時間帯を順に最大 limit 個返す。
pub fn peak_hours(hist: &[i64], limit: usize) -> Vec<usize> {
    let mut indexed: Vec<(i64, usize)> = hist
        .iter()
        .enumerate()
        .filter(|(_, count)| **count > 0)
        .map(|(hour, count)| (*count, hour))
        .collect();
    indexed.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    indexed
        .into_iter()
        .take(limit)
        .map(|(_, hour)| hour)
        .collect()
}

/// 1人分の表示用指標。betweenness が None のときは「—」表示。
#[derive(Debug, Clone, PartialEq)]
pub struct PersonMetrics {
    pub sent: i64,
    pub received: i64,
    pub pagerank: f64,
    pub betweenness: Option<f64>,
    pub cluster_label: Option<String>,
    pub cluster_size: usize,
    pub partners: Vec<(u64, i64, i64)>,
}

impl Default for PersonMetrics {
    fn default() -> Self {
        Self {
            sent: 0,
            received: 0,
            pagerank: 0.0,
            betweenness: None,
            cluster_label: None,
            cluster_size: 0,
            partners: Vec::new(),
        }
    }
}

/// 対象者1人分の指標をまとめて計算する（グラフ全体の計算を含む）。
pub fn analyze(edges: &Edges, user_id: u64) -> PersonMetrics {
    let ranks = pagerank(edges);
    let centrality = betweenness(edges);
    let clusters = components(edges);
    let (label, size) = match clusters.get(&user_id) {
        Some((label, size)) => (Some(label.clone()), *size),
        None => (None, 0),
    };
    PersonMetrics {
        sent: out_total(edges, user_id),
        received: in_total(edges, user_id),
        pagerank: ranks.get(&user_id).copied().unwrap_or(0.0),
        betweenness: centrality
            .as_ref()
            .map(|c| c.get(&user_id).copied().unwrap_or(0.0)),
        cluster_label: label,
        cluster_size: size,
        partners: top_partners(edges, user_id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_edges() -> Edges {
        let mut edges = Edges::new();
        edges.insert(1, BTreeMap::from([(2, 3), (3, 1)]));
        edges.insert(2, BTreeMap::from([(3, 2), (4, 1)]));
        edges.insert(3, BTreeMap::from([(1, 1), (4, 4)]));
        edges.insert(4, BTreeMap::new());
        edges.insert(5, BTreeMap::from([(6, 2)]));
        edges.insert(6, BTreeMap::from([(5, 1)]));
        edges
    }

    fn approx(map: &BTreeMap<u64, f64>, key: u64, expected: f64) {
        let value = map[&key];
        assert!(
            (value - expected).abs() < 1e-6,
            "key={key}: {value} vs oracle {expected}"
        );
    }

    #[test]
    fn totals_and_nodes_match_python_oracle() {
        let edges = sample_edges();
        assert_eq!(
            nodes_of(&edges).into_iter().collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 5, 6]
        );
        assert_eq!(out_total(&edges, 1), 4);
        assert_eq!(in_total(&edges, 1), 1);
        assert_eq!(out_total(&edges, 4), 0);
        assert_eq!(in_total(&edges, 4), 5);
        assert_eq!(out_total(&edges, 99), 0);
    }

    #[test]
    fn pagerank_matches_python_oracle() {
        // Python 原本 pagerank の実行結果（小数第6位まで）。
        let ranks = pagerank(&sample_edges());
        approx(&ranks, 1, 0.063343);
        approx(&ranks, 2, 0.085523);
        approx(&ranks, 3, 0.107066);
        approx(&ranks, 4, 0.142178);
        approx(&ranks, 5, 0.300945);
        approx(&ranks, 6, 0.300945);
        let sum: f64 = ranks.values().sum();
        assert!((sum - 1.0).abs() < 1e-6);
        assert!(pagerank(&Edges::new()).is_empty());
    }

    #[test]
    fn betweenness_matches_python_oracle() {
        let edges = sample_edges();
        let centrality = betweenness(&edges).unwrap();
        approx(&centrality, 1, 0.05);
        approx(&centrality, 2, 0.025);
        approx(&centrality, 3, 0.075);
        approx(&centrality, 4, 0.0);
        approx(&centrality, 5, 0.0);
        approx(&centrality, 6, 0.0);
        // 上限を超えたら None。
        assert!(betweenness_with_max(&edges, 3).is_none());
        // 空グラフは空の結果（None ではない）。
        assert_eq!(betweenness(&Edges::new()), Some(BTreeMap::new()));
    }

    #[test]
    fn components_match_python_oracle() {
        let clusters = components(&sample_edges());
        for user in [1, 2, 3, 4] {
            assert_eq!(clusters[&user], ("C1".to_string(), 4));
        }
        for user in [5, 6] {
            assert_eq!(clusters[&user], ("C2".to_string(), 2));
        }
        assert!(components(&Edges::new()).is_empty());
    }

    #[test]
    fn partners_and_peak_hours_match_python_oracle() {
        let edges = sample_edges();
        assert_eq!(top_partners(&edges, 1), vec![(2, 3, 0), (3, 1, 1)]);
        assert_eq!(
            top_partners(&edges, 3),
            vec![(4, 4, 0), (1, 1, 1), (2, 0, 2)]
        );
        assert_eq!(peak_hours(&[0, 5, 5, 2, 0, 9], 3), vec![5, 1, 2]);
        assert_eq!(peak_hours(&[], 3), Vec::<usize>::new());
        assert_eq!(peak_hours(&[1; 30], 2), vec![0, 1]);
    }

    #[test]
    fn analyze_matches_python_oracle() {
        let metrics = analyze(&sample_edges(), 3);
        assert_eq!(metrics.sent, 5);
        assert_eq!(metrics.received, 3);
        assert!((metrics.pagerank - 0.107066).abs() < 1e-6);
        assert!((metrics.betweenness.unwrap() - 0.075).abs() < 1e-9);
        assert_eq!(metrics.cluster_label.as_deref(), Some("C1"));
        assert_eq!(metrics.cluster_size, 4);
        assert_eq!(metrics.partners, vec![(4, 4, 0), (1, 1, 1), (2, 0, 2)]);

        // 空グラフの対象者は betweenness が Some(0.0) になる（原本どおり）。
        let empty = analyze(&Edges::new(), 9);
        assert_eq!(empty.sent, 0);
        assert_eq!(empty.betweenness, Some(0.0));
        assert_eq!(empty.cluster_label, None);
    }
}
