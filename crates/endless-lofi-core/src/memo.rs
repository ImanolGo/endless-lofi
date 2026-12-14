//! A value kept until its input changes (docs/PLAN3.md R0).
//!
//! Much of a frame's work recomputes the same thing from the same input:
//! a filter coefficient from the sample rate, a level from a track's
//! decibels, a key-scaling power from a note's frequency. [`Memo`] keeps
//! the result and recomputes it only when the input's bits change, so the
//! value is always the one the computation would give: the output stays
//! bit-identical, for less work.

/// Up to `N` values computed together from one or two `f32` inputs (an
/// instance always uses the same number).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Memo<const N: usize> {
    key: u64,
    val: [f32; N],
}

impl<const N: usize> Memo<N> {
    /// Two NaNs, which no caller passes, so the first `get` computes.
    const EMPTY: u64 = u64::MAX;

    pub(crate) const fn new() -> Self {
        Self {
            key: Self::EMPTY,
            val: [0.0; N],
        }
    }

    /// The values for `x`: `f(x)`, computed again only if `x` changed.
    #[inline]
    pub(crate) fn get(&mut self, x: f32, f: impl FnOnce(f32) -> [f32; N]) -> [f32; N] {
        let bits = x.to_bits() as u64;
        if bits != self.key {
            self.key = bits;
            self.val = f(x);
        }
        self.val
    }

    /// The values for `x` and `y`: `f(x, y)`, computed again only if
    /// either changed.
    #[inline]
    pub(crate) fn get2(
        &mut self,
        x: f32,
        y: f32,
        f: impl FnOnce(f32, f32) -> [f32; N],
    ) -> [f32; N] {
        let bits = (x.to_bits() as u64) << 32 | y.to_bits() as u64;
        if bits != self.key {
            self.key = bits;
            self.val = f(x, y);
        }
        self.val
    }
}

impl<const N: usize> Default for Memo<N> {
    fn default() -> Self {
        Self::new()
    }
}

/// One value from one input.
pub(crate) type Memo1 = Memo<1>;

impl Memo1 {
    /// Like [`get`](Memo::get), for a single value.
    #[inline]
    pub(crate) fn one(&mut self, x: f32, f: impl FnOnce(f32) -> f32) -> f32 {
        self.get(x, |x| [f(x)])[0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recomputes_only_when_the_input_changes() {
        let mut calls = 0;
        let mut m = Memo1::new();
        for x in [1.0, 1.0, 2.0, 2.0, 1.0, -0.0, 0.0] {
            let v = m.one(x, |x| {
                calls += 1;
                x.exp()
            });
            assert_eq!(v.to_bits(), x.exp().to_bits());
        }
        // 1, 2, 1, -0 and 0 are new each time (-0 and 0 differ in bits).
        assert_eq!(calls, 5);
    }

    #[test]
    fn two_inputs_are_one_key() {
        let mut calls = 0;
        let mut m = Memo::<1>::new();
        for (x, y) in [(1.0, 2.0), (1.0, 2.0), (2.0, 1.0), (1.0, 2.0), (1.0, 3.0)] {
            let [v] = m.get2(x, y, |x, y| {
                calls += 1;
                [x / y]
            });
            assert_eq!(v, x / y);
        }
        assert_eq!(calls, 4);
    }
}
