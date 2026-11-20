//! One-word containers for node fields that most nodes leave empty: a
//! program has millions of nodes, so an empty `Vec` or `String` (three
//! words each) in every one of them adds up to gigabytes.

use std::fmt;
use std::ops::{Deref, DerefMut};

/// A list that is one word until something is put in it.
#[derive(Clone)]
pub struct Thin<T>(Option<Box<List<T>>>);

/// The boxed list: a box of it is the one word an empty `Thin` costs.
#[derive(Clone, Default)]
struct List<T>(Vec<T>);

impl<T: PartialEq> PartialEq for Thin<T> {
    fn eq(&self, o: &Self) -> bool {
        **self == **o
    }
}

impl<T: Eq> Eq for Thin<T> {}

impl<T: std::hash::Hash> std::hash::Hash for Thin<T> {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        (**self).hash(h)
    }
}

impl<T> Thin<T> {
    pub const fn new() -> Self {
        Thin(None)
    }

    pub fn clear(&mut self) {
        self.0 = None;
    }

    pub fn retain(&mut self, f: impl FnMut(&T) -> bool) {
        if let Some(v) = &mut self.0 {
            v.0.retain(f);
        }
    }

    pub fn truncate(&mut self, len: usize) {
        if let Some(v) = &mut self.0 {
            v.0.truncate(len);
        }
    }

    pub fn into_vec(self) -> Vec<T> {
        self.0.map_or_else(Vec::new, |b| b.0)
    }

    pub fn take(&mut self) -> Vec<T> {
        std::mem::take(self).into_vec()
    }

    pub fn capacity(&self) -> usize {
        self.0.as_ref().map_or(0, |v| v.0.capacity())
    }
}

impl<T> Default for Thin<T> {
    fn default() -> Self {
        Thin(None)
    }
}

impl<T> Deref for Thin<T> {
    type Target = Vec<T>;
    fn deref(&self) -> &Vec<T> {
        match &self.0 {
            Some(v) => &v.0,
            None => const { &Vec::new() },
        }
    }
}

impl<T> DerefMut for Thin<T> {
    fn deref_mut(&mut self) -> &mut Vec<T> {
        &mut self.0.get_or_insert_with(|| Box::new(List(Vec::new()))).0
    }
}

impl<T: fmt::Debug> fmt::Debug for Thin<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, f)
    }
}

impl<T> From<Vec<T>> for Thin<T> {
    fn from(v: Vec<T>) -> Self {
        if v.is_empty() {
            Thin(None)
        } else {
            Thin(Some(Box::new(List(v))))
        }
    }
}

impl<T> From<Thin<T>> for Vec<T> {
    fn from(t: Thin<T>) -> Self {
        t.into_vec()
    }
}

impl<T> FromIterator<T> for Thin<T> {
    fn from_iter<I: IntoIterator<Item = T>>(it: I) -> Self {
        Vec::from_iter(it).into()
    }
}

impl<T> Extend<T> for Thin<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, it: I) {
        let mut it = it.into_iter().peekable();
        if it.peek().is_some() {
            (**self).extend(it);
        }
    }
}

impl<'a, T: Copy + 'a> Extend<&'a T> for Thin<T> {
    fn extend<I: IntoIterator<Item = &'a T>>(&mut self, it: I) {
        self.extend(it.into_iter().copied());
    }
}

impl<T> IntoIterator for Thin<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;
    fn into_iter(self) -> Self::IntoIter {
        self.into_vec().into_iter()
    }
}

impl<'a, T> IntoIterator for &'a Thin<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// A string that is one word while empty.
#[derive(Clone, Default)]
pub struct ThinString(Option<Box<Text>>);

/// The boxed string of a nonempty `ThinString`.
#[derive(Clone, Default)]
struct Text(String);

impl PartialEq for ThinString {
    fn eq(&self, o: &Self) -> bool {
        **self == **o
    }
}

impl Eq for ThinString {}

impl std::hash::Hash for ThinString {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        (**self).hash(h)
    }
}

impl ThinString {
    pub const fn new() -> Self {
        ThinString(None)
    }

    pub fn clear(&mut self) {
        self.0 = None;
    }

    pub fn into_string(self) -> String {
        self.0.map_or_else(String::new, |b| b.0)
    }

    pub fn capacity(&self) -> usize {
        self.0.as_ref().map_or(0, |s| s.0.capacity())
    }
}

impl Deref for ThinString {
    type Target = String;
    fn deref(&self) -> &String {
        match &self.0 {
            Some(s) => &s.0,
            None => const { &String::new() },
        }
    }
}

impl DerefMut for ThinString {
    fn deref_mut(&mut self) -> &mut String {
        &mut self.0.get_or_insert_with(Default::default).0
    }
}

impl fmt::Debug for ThinString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, f)
    }
}

impl fmt::Display for ThinString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&**self, f)
    }
}

impl From<String> for ThinString {
    fn from(s: String) -> Self {
        if s.is_empty() {
            ThinString(None)
        } else {
            ThinString(Some(Box::new(Text(s))))
        }
    }
}

impl From<&str> for ThinString {
    fn from(s: &str) -> Self {
        s.to_string().into()
    }
}

impl From<ThinString> for String {
    fn from(t: ThinString) -> Self {
        t.into_string()
    }
}

impl PartialEq<str> for ThinString {
    fn eq(&self, o: &str) -> bool {
        **self == o
    }
}

impl PartialEq<&str> for ThinString {
    fn eq(&self, o: &&str) -> bool {
        **self == *o
    }
}
