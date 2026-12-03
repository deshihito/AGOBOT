//! ランダム通話（!saito）のマッチング状態と中継文の純粋ロジック。
//! 元: core/vc/saito.py の format_match_relay / SaitoRelay の
//! matching_queue の掃除と相手選び / peers・chat_links・_match_links
//! の張り方と _forget_link / _members_png の人数集計規則
//!
//! 対象外: 音声パケットの中継そのもの、VC への acquire/release、
//! 開始カードと参加メンバー画像の送信。
//!
//! Python 版との差分:
//! - 待機キューは (guild_id, VC にいるか) の値で持ち、Responder の
//!   実物は持たない。
//! - 状態は MatchLinks 構造体へ集約した（Python 版は cog の 3 つの
//!   dict に分かれている）。

use std::collections::HashMap;

/// 参加メンバーボードに載せる総人数の上限。
pub const MEMBERS_BOARD_MAX: usize = 60;

/// 通話中チャット中継の送信文を作る。
///
/// 先頭行は `**名前**（サーバー名）`、本文と添付 URL が続く。
/// 全体は 2000 文字（Python のスライス = 文字数）で切り詰める。
pub fn format_match_relay(
    author_name: &str,
    guild_name: &str,
    content: &str,
    attachment_urls: &[&str],
) -> String {
    let mut lines = vec![format!("**{author_name}**（{guild_name}）")];
    if !content.is_empty() {
        lines.push(content.to_string());
    }
    lines.extend(attachment_urls.iter().map(|u| u.to_string()));
    lines.join("\n").chars().take(2000).collect()
}

/// 待機キュー掃除の結果を表す 1 件（ギルド ID と「まだ VC にいるか」）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueEntry {
    pub guild_id: i64,
    pub in_voice: bool,
}

/// 自分のサーバーの古い待ちと、もう VC にいない人の待ちを取り除く。
pub fn prune_matching_queue(queue: &[QueueEntry], self_guild_id: i64) -> Vec<QueueEntry> {
    queue
        .iter()
        .copied()
        .filter(|e| e.guild_id != self_guild_id && e.in_voice)
        .collect()
}

/// 掃除済みキューから相手を選ぶ（先頭の他サーバー）。
/// 呼び出し側は選ばれた要素をキューから取り除くこと。
pub fn pick_peer(queue: &[QueueEntry], self_guild_id: i64) -> Option<usize> {
    queue.iter().position(|e| e.guild_id != self_guild_id)
}

/// 通話状態: サーバー同士の対応とテキスト中継の対応。
#[derive(Debug, Default)]
pub struct MatchLinks {
    /// guild_id → 相手の guild_id。
    pub peers: HashMap<i64, i64>,
    /// text_channel_id → 相手の text_channel_id。
    pub chat_links: HashMap<i64, i64>,
    /// guild_id → (相手 guild_id, 自分の text_channel_id, 相手の text_channel_id)。
    pub match_links: HashMap<i64, (i64, i64, i64)>,
}

impl MatchLinks {
    /// 通話開始時の張り方（_start）: peers は双方向、テキスト中継は
    /// 両方のチャンネル ID があり、かつ互いに異なる場合だけ張る。
    pub fn link(&mut self, guild_a: i64, guild_b: i64, text_a: Option<i64>, text_b: Option<i64>) {
        self.peers.insert(guild_a, guild_b);
        self.peers.insert(guild_b, guild_a);
        if let (Some(text_a), Some(text_b)) = (text_a, text_b) {
            if text_a != text_b {
                self.match_links.insert(guild_a, (guild_b, text_a, text_b));
                self.match_links.insert(guild_b, (guild_a, text_b, text_a));
                self.chat_links.insert(text_a, text_b);
                self.chat_links.insert(text_b, text_a);
            }
        }
    }

    /// このサーバー分の通話状態だけを忘れる（_forget_link）。
    pub fn forget(&mut self, guild_id: i64) {
        self.peers.remove(&guild_id);
        if let Some((_peer_id, my_text, peer_text)) = self.match_links.remove(&guild_id) {
            self.chat_links.remove(&my_text);
            self.chat_links.remove(&peer_text);
        }
    }

    pub fn peer_of(&self, guild_id: i64) -> Option<i64> {
        self.peers.get(&guild_id).copied()
    }

    /// 中継先のテキストチャンネル（無ければ中継しない）。
    pub fn chat_dest(&self, channel_id: i64) -> Option<i64> {
        self.chat_links.get(&channel_id).copied()
    }

    pub fn is_linked(&self, guild_id: i64) -> bool {
        self.match_links.contains_key(&guild_id)
    }
}

/// VC 参加者のうち Bot でない人数（開始カードの「○人が参加中」用）。
pub fn count_humans(is_bot_flags: &[bool]) -> usize {
    is_bot_flags.iter().filter(|b| !**b).count()
}

/// メンバーボードの行集計: Bot を除き、総数が上限に達したら打ち切る。
/// 戻り値は (このサーバーで載せる人数, 新しい総数)。
pub fn board_take(is_bot_flags: &[bool], total_so_far: usize) -> (usize, usize) {
    let mut total = total_so_far;
    let mut taken = 0;
    for is_bot in is_bot_flags {
        if *is_bot {
            continue;
        }
        if total >= MEMBERS_BOARD_MAX {
            break;
        }
        total += 1;
        taken += 1;
    }
    (taken, total)
}

#[cfg(test)]
mod tests {
    use super::*;

    // オラクル: Python 原本 format_match_relay を実行した実測値。
    #[test]
    fn relay_format_matches_python() {
        assert_eq!(
            format_match_relay("太郎", "鯖A", "こんにちは", &[]),
            "**太郎**（鯖A）\nこんにちは"
        );
        // 本文が空なら添付 URL がそのまま続く。
        assert_eq!(
            format_match_relay("太郎", "鯖A", "", &["http://x/1.png"]),
            "**太郎**（鯖A）\nhttp://x/1.png"
        );
        assert_eq!(
            format_match_relay("太郎", "鯖A", "a", &["u1", "u2"]),
            "**太郎**（鯖A）\na\nu1\nu2"
        );
        // 2000 文字で切り詰め。
        let long = format_match_relay("太郎", "鯖A", &"x".repeat(3000), &[]);
        assert_eq!(long.chars().count(), 2000);
    }

    #[test]
    fn queue_prune_and_pick() {
        let queue = [
            QueueEntry {
                guild_id: 1,
                in_voice: true,
            }, // 自分 → 除外
            QueueEntry {
                guild_id: 2,
                in_voice: false,
            }, // VC にいない → 除外
            QueueEntry {
                guild_id: 3,
                in_voice: true,
            },
            QueueEntry {
                guild_id: 4,
                in_voice: true,
            },
        ];
        let pruned = prune_matching_queue(&queue, 1);
        assert_eq!(
            pruned,
            [
                QueueEntry {
                    guild_id: 3,
                    in_voice: true
                },
                QueueEntry {
                    guild_id: 4,
                    in_voice: true
                },
            ]
        );
        assert_eq!(pick_peer(&pruned, 1), Some(0));
        assert_eq!(pick_peer(&[], 1), None);
        // 掃除前のキューでも自分以外（先頭の他サーバー）を選ぶ。
        assert_eq!(pick_peer(&queue, 1), Some(1));
    }

    #[test]
    fn link_and_forget() {
        let mut links = MatchLinks::default();
        links.link(1, 2, Some(10), Some(20));
        assert_eq!(links.peer_of(1), Some(2));
        assert_eq!(links.peer_of(2), Some(1));
        assert_eq!(links.chat_dest(10), Some(20));
        assert_eq!(links.chat_dest(20), Some(10));
        assert!(links.is_linked(1));
        // 片側を忘れると、その分の peers と中継が消える（相手の peers は
        // Python の _forget_link でも相手側の呼び出しで消える）。
        links.forget(1);
        assert_eq!(links.peer_of(1), None);
        assert_eq!(links.chat_dest(10), None);
        assert_eq!(links.chat_dest(20), None);
        links.forget(2);
        assert_eq!(links.peer_of(2), None);
        // 同じテキストチャンネル同士は中継を張らない。
        let mut links = MatchLinks::default();
        links.link(1, 2, Some(10), Some(10));
        assert_eq!(links.peer_of(1), Some(2));
        assert_eq!(links.chat_dest(10), None);
        // テキストチャンネルが無い場合も中継なし。
        let mut links = MatchLinks::default();
        links.link(1, 2, None, Some(20));
        assert_eq!(links.chat_dest(20), None);
    }

    #[test]
    fn member_counting() {
        assert_eq!(count_humans(&[false, true, false]), 2);
        assert_eq!(count_humans(&[]), 0);
        // 上限 60 で打ち切り（サーバーをまたいで総数で数える）。
        let flags = vec![false; 50];
        let (taken, total) = board_take(&flags, 30);
        assert_eq!((taken, total), (30, 60));
        let (taken, total) = board_take(&[true, false], total);
        assert_eq!((taken, total), (0, 60));
    }
}
