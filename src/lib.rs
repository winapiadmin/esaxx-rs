//! Small wrapper around sentencepiece's esaxx suffix array C++ library.
//! Usage
//!
//! ```rust
//! #[cfg(feature="cpp")]
//! {
//! let string = "abracadabra";
//! let suffix = esaxx_rs::suffix(string).unwrap();
//! let chars: Vec<_> = string.chars().collect();
//! let mut iter = suffix.iter();
//! assert_eq!(iter.next().unwrap(), (&chars[..4], 2)); // abra
//! assert_eq!(iter.next(), Some((&chars[..1], 5))); // a
//! assert_eq!(iter.next(), Some((&chars[1..4], 2))); // bra
//! assert_eq!(iter.next(), Some((&chars[2..4], 2))); // ra
//! assert_eq!(iter.next(), Some((&chars[..0], 11))); // ''
//! assert_eq!(iter.next(), None);
//! }
//! ```
//!
//! The previous version uses unsafe optimized c++ code.
//! There exists another implementation a bit slower (~2x slower) that uses
//! safe rust. It's a bit slower because it uses usize (mostly 64bit) instead of i32 (32bit).
//! But it does seems to fix a few OOB issues in the cpp version
//! (which never seemed to cause real problems in tests but still.)
//!
//! ```rust
//! let string = "abracadabra";
//! let suffix = esaxx_rs::suffix_rs(string).unwrap();
//! let chars: Vec<_> = string.chars().collect();
//! let mut iter = suffix.iter();
//! assert_eq!(iter.next().unwrap(), (&chars[..4], 2)); // abra
//! assert_eq!(iter.next(), Some((&chars[..1], 5))); // a
//! assert_eq!(iter.next(), Some((&chars[1..4], 2))); // bra
//! assert_eq!(iter.next(), Some((&chars[2..4], 2))); // ra
//! assert_eq!(iter.next(), Some((&chars[..0], 11))); // ''
//! assert_eq!(iter.next(), None);
//! ```

use std::convert::TryInto;
mod esa;
mod sais;
mod types;

use esa::esaxx_rs;
use types::SuffixError;

#[cfg(feature = "cc")]
extern "C" {
    fn esaxx_int32(
        // This is char32
        T: *const u32,
        SA: *mut i32,
        L: *mut i32,
        R: *mut i32,
        D: *mut i32,
        n: u32,
        k: u32,
        nodeNum: &mut u32,
    ) -> i32;
}

#[cfg(feature = "cc")]
fn esaxx(
    chars: &[char],
    sa: &mut [i32],
    l: &mut [i32],
    r: &mut [i32],
    d: &mut [i32],
    alphabet_size: u32,
    node_num: &mut u32,
) -> Result<(), SuffixError> {
    let n = chars.len();
    if sa.len() != n || l.len() != n || r.len() != n || d.len() != n {
        return Err(SuffixError::InvalidLength);
    }
    unsafe {
        let err = esaxx_int32(
            chars.as_ptr() as *const u32,
            sa.as_mut_ptr(),
            l.as_mut_ptr(),
            r.as_mut_ptr(),
            d.as_mut_ptr(),
            n.try_into().unwrap(),
            alphabet_size,
            node_num,
        );
        if err != 0 {
            return Err(SuffixError::Internal);
        }
    }
    Ok(())
}

pub struct SuffixIterator<'a, T, C = Vec<char>> {
    i: usize,
    suffix: &'a Suffix<T, C>,
}

/// Suffix array over `chars`. `C` is the storage for `chars` and defaults
/// to `Vec<char>` (owned), which keeps the historical `Suffix<T>` spelling
/// working: `Suffix<i32>` and `Suffix<usize>` are unchanged. Built with
/// `suffix_chars` / [`suffix_chars_rs`], `C` is `&'a [char]` instead —
/// the caller's slice is borrowed, zero-copy.
pub struct Suffix<T, C = Vec<char>> {
    chars: C,
    sa: Vec<T>,
    l: Vec<T>,
    r: Vec<T>,
    d: Vec<T>,
    node_num: usize,
}

/// Creates the suffix array and provides an iterator over its items (Rust version)
/// See `suffix`
///
/// Gives you an iterator over the suffixes of the input array and their count within
/// the input string.
/// ```rust
/// let string = "abracadabra";
/// let suffix = esaxx_rs::suffix_rs(string).unwrap();
/// let chars: Vec<_> = string.chars().collect();
/// let mut iter = suffix.iter();
/// assert_eq!(iter.next().unwrap(), (&chars[..4], 2)); // abra
/// assert_eq!(iter.next(), Some((&chars[..1], 5))); // a
/// assert_eq!(iter.next(), Some((&chars[1..4], 2))); // bra
/// assert_eq!(iter.next(), Some((&chars[2..4], 2))); // ra
/// assert_eq!(iter.next(), Some((&chars[..0], 11))); // ''
/// assert_eq!(iter.next(), None);
/// ```
pub fn suffix_rs(string: &str) -> Result<Suffix<usize>, SuffixError> {
    let chars: Vec<_> = string.chars().collect();
    suffix_rs_from_chars(chars)
}

fn suffix_rs_from_chars<C: AsRef<[char]>>(chars: C) -> Result<Suffix<usize, C>, SuffixError> {
    let n = chars.as_ref().len();
    let mut sa = vec![0; n];
    let mut l = vec![0; n];
    let mut r = vec![0; n];
    let mut d = vec![0; n];
    let alphabet_size = 0x110000; // All UCS4 range.
    let node_num = esaxx_rs(
        &chars.as_ref().iter().map(|c| *c as u32).collect::<Vec<_>>(),
        &mut sa,
        &mut l,
        &mut r,
        &mut d,
        alphabet_size,
    )?;
    Ok(Suffix {
        chars,
        sa,
        l,
        r,
        d,
        node_num,
    })
}

/// Creates the suffix array from an existing char slice, without copying
/// it (Rust version). The returned [`Suffix`] borrows `chars`, so `chars`
/// must outlive it. See [`suffix_chars_rs_owned`] to move a `Vec<char>` in
/// instead of borrowing a slice.
///
/// ```rust
/// let chars: Vec<char> = "abracadabra".chars().collect();
/// let suffix = esaxx_rs::suffix_chars_rs(&chars).unwrap();
/// // Zero-copy: the suffix array views the very same slice.
/// assert!(std::ptr::eq(suffix.chars(), &chars[..]));
/// assert_eq!(suffix.iter().next(), Some((&chars[..4], 2))); // abra
/// ```
pub fn suffix_chars_rs<'a>(chars: &'a [char]) -> Result<Suffix<usize, &'a [char]>, SuffixError> {
    suffix_rs_from_chars(chars)
}

/// Creates the suffix array from an owned `Vec<char>`, moving it into the
/// returned [`Suffix`] without copying its elements (Rust version).
///
/// ```rust
/// let chars: Vec<char> = "abracadabra".chars().collect();
/// let expected: Vec<char> = chars.clone();
/// let suffix = esaxx_rs::suffix_chars_rs_owned(chars).unwrap();
/// assert_eq!(suffix.chars(), &expected[..]);
/// assert_eq!(suffix.iter().next(), Some((&expected[..4], 2))); // abra
/// ```
pub fn suffix_chars_rs_owned(chars: Vec<char>) -> Result<Suffix<usize>, SuffixError> {
    suffix_rs_from_chars(chars)
}

/// Creates the suffix array and provides an iterator over its items (c++ unsafe version)
///
/// Gives you an iterator over the suffixes of the input array and their count within
/// the input string.
/// ```rust
/// let string = "abracadabra";
/// let suffix = esaxx_rs::suffix(string).unwrap();
/// let chars: Vec<_> = string.chars().collect();
/// let mut iter = suffix.iter();
/// assert_eq!(iter.next().unwrap(), (&chars[..4], 2)); // abra
/// assert_eq!(iter.next(), Some((&chars[..1], 5))); // a
/// assert_eq!(iter.next(), Some((&chars[1..4], 2))); // bra
/// assert_eq!(iter.next(), Some((&chars[2..4], 2))); // ra
/// assert_eq!(iter.next(), Some((&chars[..0], 11))); // ''
/// assert_eq!(iter.next(), None);
/// ```
#[cfg(feature = "cpp")]
pub fn suffix(string: &str) -> Result<Suffix<i32>, SuffixError> {
    let chars: Vec<_> = string.chars().collect();
    suffix_from_chars(chars)
}

#[cfg(feature = "cpp")]
fn suffix_from_chars<C: AsRef<[char]>>(chars: C) -> Result<Suffix<i32, C>, SuffixError> {
    let n = chars.as_ref().len();
    let mut sa = vec![0; n];
    let mut l = vec![0; n];
    let mut r = vec![0; n];
    let mut d = vec![0; n];
    let mut node_num = 0;
    let alphabet_size = 0x110000; // All UCS4 range.
    esaxx(
        chars.as_ref(),
        &mut sa,
        &mut l,
        &mut r,
        &mut d,
        alphabet_size,
        &mut node_num,
    )?;
    Ok(Suffix {
        chars,
        sa,
        l,
        r,
        d,
        node_num: node_num.try_into()?,
    })
}

/// Creates the suffix array from an existing char slice, without copying
/// it (c++ version). The returned [`Suffix`] borrows `chars`, so `chars`
/// must outlive it. See [`suffix_chars_owned`] to move a `Vec<char>` in
/// instead of borrowing a slice.
///
/// ```rust
/// #[cfg(feature="cpp")]
/// {
/// let chars: Vec<char> = "abracadabra".chars().collect();
/// let suffix = esaxx_rs::suffix_chars(&chars).unwrap();
/// // Zero-copy: the suffix array views the very same slice.
/// assert!(std::ptr::eq(suffix.chars(), &chars[..]));
/// assert_eq!(suffix.iter().next(), Some((&chars[..4], 2))); // abra
/// }
/// ```
#[cfg(feature = "cpp")]
pub fn suffix_chars<'a>(chars: &'a [char]) -> Result<Suffix<i32, &'a [char]>, SuffixError> {
    suffix_from_chars(chars)
}

/// Creates the suffix array from an owned `Vec<char>`, moving it into the
/// returned [`Suffix`] without copying its elements (c++ version).
///
/// ```rust
/// #[cfg(feature="cpp")]
/// {
/// let chars: Vec<char> = "abracadabra".chars().collect();
/// let expected: Vec<char> = chars.clone();
/// let suffix = esaxx_rs::suffix_chars_owned(chars).unwrap();
/// assert_eq!(suffix.chars(), &expected[..]);
/// assert_eq!(suffix.iter().next(), Some((&expected[..4], 2))); // abra
/// }
/// ```
#[cfg(feature = "cpp")]
pub fn suffix_chars_owned(chars: Vec<char>) -> Result<Suffix<i32>, SuffixError> {
    suffix_from_chars(chars)
}

impl<T, C: AsRef<[char]>> Suffix<T, C> {
    pub fn iter(&self) -> SuffixIterator<'_, T, C> {
        SuffixIterator { i: 0, suffix: self }
    }

    /// The characters this suffix array was built over. For suffixes built
    /// with `suffix_chars` / [`suffix_chars_rs`] this is the caller's
    /// original slice (zero-copy).
    pub fn chars(&self) -> &[char] {
        self.chars.as_ref()
    }
}

impl<'a, C: AsRef<[char]>> Iterator for SuffixIterator<'a, i32, C> {
    type Item = (&'a [char], u32);

    fn next(&mut self) -> Option<Self::Item> {
        let index = self.i;
        if index == self.suffix.node_num {
            None
        } else {
            let left: usize = self.suffix.l[index].try_into().ok()?;
            let offset: usize = self.suffix.sa[left].try_into().ok()?;
            let len: usize = self.suffix.d[index].try_into().ok()?;
            let freq: u32 = (self.suffix.r[index] - self.suffix.l[index])
                .try_into()
                .ok()?;
            self.i += 1;
            Some((&self.suffix.chars.as_ref()[offset..offset + len], freq))
        }
    }
}

impl<'a, C: AsRef<[char]>> Iterator for SuffixIterator<'a, usize, C> {
    type Item = (&'a [char], u32);

    fn next(&mut self) -> Option<Self::Item> {
        let index = self.i;
        if index == self.suffix.node_num {
            None
        } else {
            let left: usize = self.suffix.l[index];
            let offset: usize = self.suffix.sa[left];
            let len: usize = self.suffix.d[index];
            let freq: u32 = (self.suffix.r[index] - self.suffix.l[index])
                .try_into()
                .unwrap();
            self.i += 1;
            Some((&self.suffix.chars.as_ref()[offset..offset + len], freq))
        }
    }
}

#[cfg(test)]
#[cfg(feature = "cpp")]
mod cpp_tests {
    use super::*;

    #[test]
    fn test_esaxx() {
        let string = "abracadabra".to_string();
        let chars: Vec<_> = string.chars().collect();
        let n = chars.len();
        let mut sa = vec![0; n];
        let mut l = vec![0; n];
        let mut r = vec![0; n];
        let mut d = vec![0; n];
        let mut node_num = 0;
        let alphabet_size = 0x110000; // All UCS4 range.

        esaxx(
            &chars,
            &mut sa,
            &mut l,
            &mut r,
            &mut d,
            alphabet_size,
            &mut node_num,
        )
        .unwrap();
        assert_eq!(node_num, 5);
        assert_eq!(sa, vec![10, 7, 0, 3, 5, 8, 1, 4, 6, 9, 2]);
        assert_eq!(l, vec![1, 0, 5, 9, 0, 0, 3, 0, 0, 0, 2]);
        assert_eq!(r, vec![3, 5, 7, 11, 11, 1, 0, 1, 0, 0, 0]);
        assert_eq!(d, vec![4, 1, 3, 2, 0, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn test_esaxx_long() {
        let string = "Lorem Ipsum is simply dummy text of the printing and typesetting industry. Lorem Ipsum has been the industry's standard dummy text ever since the 1500s, when an unknown printer took a galley of type and scrambled it to make a type specimen book. It has survived not only five centuries, but also the leap into electronic typesetting, remaining essentially unchanged. It was popularised in the 1960s with the release of Letraset sheets containing Lorem Ipsum passages, and more recently with desktop publishing software like Aldus PageMaker including versions of Lorem Ipsum.".to_string();
        let chars: Vec<_> = string.chars().collect();
        let n = chars.len();
        let mut sa = vec![0; n];
        let mut l = vec![0; n];
        let mut r = vec![0; n];
        let mut d = vec![0; n];
        let mut node_num = 0;
        let alphabet_size = 0x110000; // All UCS4 range.

        esaxx(
            &chars,
            &mut sa,
            &mut l,
            &mut r,
            &mut d,
            alphabet_size,
            &mut node_num,
        )
        .unwrap();
        assert_eq!(chars.len(), 574);
        assert_eq!(node_num, 260);
        // assert_eq!(sa, vec![10, 7, 0, 3, 5, 8, 1, 4, 6, 9, 2]);
        // assert_eq!(l, vec![1, 0, 5, 9, 0, 0, 3, 0, 0, 0, 2]);
        // assert_eq!(r, vec![3, 5, 7, 11, 11, 1, 0, 1, 0, 0, 0]);
        // assert_eq!(d, vec![4, 1, 3, 2, 0, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn test_suffix() {
        let suffix = suffix("abracadabra").unwrap();
        assert_eq!(suffix.node_num, 5);
        assert_eq!(suffix.sa, vec![10, 7, 0, 3, 5, 8, 1, 4, 6, 9, 2]);
        assert_eq!(suffix.l, vec![1, 0, 5, 9, 0, 0, 3, 0, 0, 0, 2]);
        assert_eq!(suffix.r, vec![3, 5, 7, 11, 11, 1, 0, 1, 0, 0, 0]);
        assert_eq!(suffix.d, vec![4, 1, 3, 2, 0, 0, 0, 0, 0, 0, 0]);

        let mut iter = suffix.iter();
        let chars: Vec<_> = "abracadabra".chars().collect();
        assert_eq!(iter.next(), Some((&chars[..4], 2))); // abra
        assert_eq!(iter.next(), Some((&chars[..1], 5))); // a
        assert_eq!(iter.next(), Some((&chars[1..4], 2))); // bra
        assert_eq!(iter.next(), Some((&chars[2..4], 2))); // ra
        assert_eq!(iter.next(), Some((&chars[..0], 11))); // ''
        assert_eq!(iter.next(), None);
    }

    #[test]
    fn test_suffix_chars_borrowed() {
        let chars: Vec<char> = "abracadabra".chars().collect();
        let suffix = suffix_chars(&chars).unwrap();
        // Zero-copy: same underlying slice, not a clone.
        assert!(std::ptr::eq(suffix.chars(), &chars[..]));
        assert_eq!(suffix.node_num, 5);
        let mut iter = suffix.iter();
        assert_eq!(iter.next(), Some((&chars[..4], 2))); // abra
        assert_eq!(iter.next(), Some((&chars[..1], 5))); // a
        assert_eq!(iter.next(), Some((&chars[1..4], 2))); // bra
        assert_eq!(iter.next(), Some((&chars[2..4], 2))); // ra
        assert_eq!(iter.next(), Some((&chars[..0], 11))); // ''
        assert_eq!(iter.next(), None);
    }

    #[test]
    fn test_api_compat_cpp() {
        // Pre-existing public API spellings must keep compiling unchanged.
        let by_name: Suffix<i32> = suffix("abracadabra").unwrap();
        let owned: Suffix<i32> = suffix_chars_owned("abracadabra".chars().collect()).unwrap();
        let chars: Vec<char> = "abracadabra".chars().collect();
        let borrowed: Suffix<i32, &[char]> = suffix_chars(&chars).unwrap();
        let it: SuffixIterator<'_, i32> = by_name.iter();
        let old_fn: fn(&str) -> Result<Suffix<i32>, SuffixError> = suffix;
        assert_eq!(old_fn("abracadabra").unwrap().iter().count(), it.count());
        assert_eq!(owned.iter().count(), 5);
        assert_eq!(borrowed.iter().count(), 5);
    }

    #[test]
    fn test_suffix_chars_owned() {
        let chars: Vec<char> = "abracadabra".chars().collect();
        let expected = chars.clone();
        let suffix = suffix_chars_owned(chars).unwrap();
        assert_eq!(suffix.chars(), &expected[..]);
        assert_eq!(suffix.node_num, 5);
        let mut iter = suffix.iter();
        assert_eq!(iter.next(), Some((&expected[..4], 2))); // abra
        assert_eq!(iter.next(), Some((&expected[..1], 5))); // a
        assert_eq!(iter.next(), Some((&expected[1..4], 2))); // bra
        assert_eq!(iter.next(), Some((&expected[2..4], 2))); // ra
        assert_eq!(iter.next(), Some((&expected[..0], 11))); // ''
        assert_eq!(iter.next(), None);
    }
}

#[cfg(test)]
mod rs_tests {
    use super::*;

    #[test]
    fn test_esaxx_rs() {
        let string = "abracadabra".to_string();
        let chars: Vec<_> = string.chars().map(|c| c as u32).collect();
        let n = chars.len();
        let mut sa = vec![0; n];
        let mut l = vec![0; n];
        let mut r = vec![0; n];
        let mut d = vec![0; n];
        let alphabet_size = 0x110000; // All UCS4 range.

        let node_num = esaxx_rs(&chars, &mut sa, &mut l, &mut r, &mut d, alphabet_size).unwrap();
        println!("Node num {}", node_num);
        println!("sa {:?}", sa);
        println!("l {:?}", l);
        println!("r {:?}", r);
        println!("d {:?}", d);
        assert_eq!(node_num, 5);
        assert_eq!(sa, vec![10, 7, 0, 3, 5, 8, 1, 4, 6, 9, 2]);
        assert_eq!(l, vec![1, 0, 5, 9, 0, 0, 3, 0, 0, 0, 2]);
        assert_eq!(r, vec![3, 5, 7, 11, 11, 1, 0, 1, 0, 0, 0]);
        assert_eq!(d, vec![4, 1, 3, 2, 0, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn test_esaxx_rs_long() {
        let string = "Lorem Ipsum is simply dummy text of the printing and typesetting industry. Lorem Ipsum has been the industry's standard dummy text ever since the 1500s, when an unknown printer took a galley of type and scrambled it to make a type specimen book. It has survived not only five centuries, but also the leap into electronic typesetting, remaining essentially unchanged. It was popularised in the 1960s with the release of Letraset sheets containing Lorem Ipsum passages, and more recently with desktop publishing software like Aldus PageMaker including versions of Lorem Ipsum.".to_string();
        let chars: Vec<_> = string.chars().map(|c| c as u32).collect();
        let n = chars.len();
        let mut sa = vec![0; n];
        let mut l = vec![0; n];
        let mut r = vec![0; n];
        let mut d = vec![0; n];
        let alphabet_size = 0x110000; // All UCS4 range.

        let node_num = esaxx_rs(&chars, &mut sa, &mut l, &mut r, &mut d, alphabet_size).unwrap();
        assert_eq!(chars.len(), 574);
        assert_eq!(node_num, 260);
        // assert_eq!(sa, vec![10, 7, 0, 3, 5, 8, 1, 4, 6, 9, 2]);
        // assert_eq!(l, vec![1, 0, 5, 9, 0, 0, 3, 0, 0, 0, 2]);
        // assert_eq!(r, vec![3, 5, 7, 11, 11, 1, 0, 1, 0, 0, 0]);
        // assert_eq!(d, vec![4, 1, 3, 2, 0, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn test_suffix_rs() {
        let suffix = suffix_rs("abracadabra").unwrap();
        assert_eq!(suffix.node_num, 5);
        assert_eq!(suffix.sa, vec![10, 7, 0, 3, 5, 8, 1, 4, 6, 9, 2]);
        assert_eq!(suffix.l, vec![1, 0, 5, 9, 0, 0, 3, 0, 0, 0, 2]);
        assert_eq!(suffix.r, vec![3, 5, 7, 11, 11, 1, 0, 1, 0, 0, 0]);
        assert_eq!(suffix.d, vec![4, 1, 3, 2, 0, 0, 0, 0, 0, 0, 0]);

        let mut iter = suffix.iter();
        let chars: Vec<_> = "abracadabra".chars().collect();
        assert_eq!(iter.next(), Some((&chars[..4], 2))); // abra
        assert_eq!(iter.next(), Some((&chars[..1], 5))); // a
        assert_eq!(iter.next(), Some((&chars[1..4], 2))); // bra
        assert_eq!(iter.next(), Some((&chars[2..4], 2))); // ra
        assert_eq!(iter.next(), Some((&chars[..0], 11))); // ''
        assert_eq!(iter.next(), None);
    }

    #[test]
    fn test_suffix_chars_rs_borrowed() {
        let chars: Vec<char> = "abracadabra".chars().collect();
        let suffix = suffix_chars_rs(&chars).unwrap();
        // Zero-copy: same underlying slice, not a clone.
        assert!(std::ptr::eq(suffix.chars(), &chars[..]));
        assert_eq!(suffix.node_num, 5);
        let mut iter = suffix.iter();
        assert_eq!(iter.next(), Some((&chars[..4], 2))); // abra
        assert_eq!(iter.next(), Some((&chars[..1], 5))); // a
        assert_eq!(iter.next(), Some((&chars[1..4], 2))); // bra
        assert_eq!(iter.next(), Some((&chars[2..4], 2))); // ra
        assert_eq!(iter.next(), Some((&chars[..0], 11))); // ''
        assert_eq!(iter.next(), None);
    }

    #[test]
    fn test_api_compat_rs() {
        // Pre-existing public API spellings must keep compiling unchanged.
        let by_name: Suffix<usize> = suffix_rs("abracadabra").unwrap();
        let owned: Suffix<usize> = suffix_chars_rs_owned("abracadabra".chars().collect()).unwrap();
        let chars: Vec<char> = "abracadabra".chars().collect();
        let borrowed: Suffix<usize, &[char]> = suffix_chars_rs(&chars).unwrap();
        let it: SuffixIterator<'_, usize> = by_name.iter();
        let old_fn: fn(&str) -> Result<Suffix<usize>, SuffixError> = suffix_rs;
        assert_eq!(old_fn("abracadabra").unwrap().iter().count(), it.count());
        assert_eq!(owned.iter().count(), 5);
        assert_eq!(borrowed.iter().count(), 5);
    }

    #[test]
    fn test_suffix_chars_rs_owned() {
        let chars: Vec<char> = "abracadabra".chars().collect();
        let expected = chars.clone();
        let suffix = suffix_chars_rs_owned(chars).unwrap();
        assert_eq!(suffix.chars(), &expected[..]);
        assert_eq!(suffix.node_num, 5);
        let mut iter = suffix.iter();
        assert_eq!(iter.next(), Some((&expected[..4], 2))); // abra
        assert_eq!(iter.next(), Some((&expected[..1], 5))); // a
        assert_eq!(iter.next(), Some((&expected[1..4], 2))); // bra
        assert_eq!(iter.next(), Some((&expected[2..4], 2))); // ra
        assert_eq!(iter.next(), Some((&expected[..0], 11))); // ''
        assert_eq!(iter.next(), None);
    }

    #[test]
    fn test_out_of_bounds_bug() {
        let string = "banana$band$$";
        suffix_rs(string).unwrap();
    }
}
