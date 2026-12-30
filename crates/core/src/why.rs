//! Why a source gave nothing. Only our own words: never a reply's text, a key or a query.

use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Why {
    NeedsKey,
    NeedsAddress,
    TurnedAway,
    OutOfCredit,
    RateLimited,
    /// Not asked: it refused a moment ago.
    Resting { minutes: u64 },
    Slow,
    Unreachable,
    /// It redirects; a key isn't sent on to another address.
    Moved,
    Server { status: u16 },
    Refused { code: String },
    BadReply,
}

impl Why {
    pub fn zh(&self) -> String {
        match self {
            Why::NeedsKey => "还没填密钥".into(),
            Why::NeedsAddress => "还没填地址".into(),
            Why::TurnedAway => "密钥不对，或者没有权限".into(),
            Why::OutOfCredit => "额度用完了".into(),
            Why::RateLimited => "问得太频繁，被限流了".into(),
            Why::Resting { minutes } => format!("刚被拒绝过，{minutes} 分钟后再试"),
            Why::Slow => "没等到回答".into(),
            Why::Unreachable => "连不上，检查网络或代理".into(),
            Why::Moved => "它转去了别的地址，请直接填那个地址".into(),
            Why::Server { status } => format!("对方服务出错（{status}）"),
            Why::Refused { code } => format!("对方拒绝了（{code}）"),
            Why::BadReply => "回答的格式看不懂".into(),
        }
    }

    pub fn en(&self) -> String {
        match self {
            Why::NeedsKey => "no key".into(),
            Why::NeedsAddress => "no address".into(),
            Why::TurnedAway => "key turned away".into(),
            Why::OutOfCredit => "out of credit".into(),
            Why::RateLimited => "rate limited".into(),
            Why::Resting { minutes } => format!("refused a moment ago, asked again in {minutes} min"),
            Why::Slow => "no answer in time".into(),
            Why::Unreachable => "can't be reached".into(),
            Why::Moved => "redirects to another address".into(),
            Why::Server { status } => format!("server error {status}"),
            Why::Refused { code } => format!("refused ({code})"),
            Why::BadReply => "unreadable reply".into(),
        }
    }

    pub fn of_status(status: u16) -> Why {
        match status {
            401 | 403 => Why::TurnedAway,
            402 => Why::OutOfCredit,
            429 => Why::RateLimited,
            300..=399 => Why::Moved,
            500..=599 => Why::Server { status },
            _ => Why::Refused { code: status.to_string() },
        }
    }
}
