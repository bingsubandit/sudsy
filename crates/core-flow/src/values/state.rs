//! What is known of one local on one path, and the join of two paths.

/// Bits of [`Fact::init`].
pub const UNINIT: u8 = 1;
pub const INIT: u8 = 2;
/// Bits of [`Fact::null`].
pub const NULL: u8 = 1;
pub const NONNULL: u8 = 2;
/// The pointer holds an allocation result that was not compared with null.
pub const ALLOC: u8 = 4;

/// Facts of one local; a bit is set when some path to the point has it, so a join is an or.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fact {
    pub init: u8,
    pub null: u8,
}

impl Fact {
    /// A name that is not followed, or a value nothing is known of.
    pub const UNTRACKED: Fact = Fact { init: INIT, null: 0 };
    pub const DECLARED: Fact = Fact {
        init: UNINIT,
        null: 0,
    };

    pub fn join(self, other: Fact) -> Fact {
        Fact {
            init: self.init | other.init,
            null: self.null | other.null,
        }
    }
}

/// The facts of every tracked local at a point, or `None` where no path arrives.
pub type St = Option<Vec<Fact>>;

/// The state where two paths meet.
pub fn join(a: St, b: St) -> St {
    match (a, b) {
        (None, x) | (x, None) => x,
        (Some(mut a), Some(b)) => {
            if a.len() < b.len() {
                a.resize(b.len(), Fact::UNTRACKED);
            }
            for (i, f) in a.iter_mut().enumerate() {
                *f = f.join(b.get(i).copied().unwrap_or(Fact::UNTRACKED));
            }
            Some(a)
        }
    }
}
