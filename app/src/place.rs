use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rookery::store::{self, FolderId, Query, Rule};

const RECENT_SPAN: Duration = Duration::from_secs(7 * 24 * 60 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    All,
    Inbox,
    Recent,
    Untagged,
    Trash,
    Folder(FolderId),
}

impl Place {
    pub fn query(self) -> Query {
        let all = Query::default();
        match self {
            Self::All => all,
            Self::Inbox => all.with(Rule::Unfiled),
            Self::Recent => all.with(Rule::AddedSince(milliseconds_ago(RECENT_SPAN))),
            Self::Untagged => all.with(Rule::Untagged),
            Self::Trash => Query {
                place: store::Place::Trash,
                ..all
            },
            Self::Folder(folder) => all.with(Rule::Folder(folder)),
        }
    }

    pub const fn folder_id(self) -> Option<FolderId> {
        match self {
            Self::Folder(folder) => Some(folder),
            Self::All | Self::Inbox | Self::Recent | Self::Untagged | Self::Trash => None,
        }
    }
}

fn milliseconds_ago(span: Duration) -> i64 {
    SystemTime::now()
        .checked_sub(span)
        .and_then(|before| before.duration_since(UNIX_EPOCH).ok())
        .and_then(|since_epoch| i64::try_from(since_epoch.as_millis()).ok())
        .unwrap_or_default()
}
