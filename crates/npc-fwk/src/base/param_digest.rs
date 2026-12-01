/*
 * niepce - npc-engine/library/param_digest.rs
 *
 * Copyright (C) 2023-2026 Hubert Figuière
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <http://www.gnu.org/licenses/>.
 */

use md5::Digest;
use num_traits::AsPrimitive;

use crate::PropertyBag;
use crate::base::{PropertyValue, Size, propertyvalue::MixedString};

/// Definition of the digester
pub type ParamDigester = md5::Md5;

/// Trait for digest on the params. This uses md5 and is
/// not cryptographically secure.
pub trait ParamDigest {
    fn digest_update(&self, digest: &mut ParamDigester);
}

impl ParamDigest for Size {
    fn digest_update(&self, digest: &mut ParamDigester) {
        digest.update(self.w.to_le_bytes());
        digest.update(self.h.to_le_bytes());
    }
}

impl ParamDigest for String {
    fn digest_update(&self, digest: &mut ParamDigester) {
        digest.update(self.as_bytes());
    }
}

impl ParamDigest for MixedString {
    fn digest_update(&self, digest: &mut ParamDigester) {
        match *self {
            MixedString::Str(ref s) => {
                digest.update("Str");
                s.digest_update(digest);
            }
            MixedString::Mix(ref s) => {
                digest.update("Mix");
                s.digest_update(digest);
            }
        }
    }
}

impl<I> ParamDigest for PropertyBag<I>
where
    I: AsPrimitive<u32>,
{
    fn digest_update(&self, digest: &mut ParamDigester) {
        for (key, value) in &self.map {
            digest.update(key.as_().to_le_bytes());
            value.digest_update(digest);
        }
    }
}

impl<T> ParamDigest for Vec<T>
where
    T: ParamDigest,
{
    fn digest_update(&self, digest: &mut ParamDigester) {
        digest.update(self.len().to_le_bytes());
        for s in self {
            s.digest_update(digest);
        }
    }
}

impl ParamDigest for PropertyValue {
    fn digest_update(&self, digest: &mut ParamDigester) {
        match *self {
            Self::Empty => digest.update("Empty"),
            Self::Unset => digest.update("Unset"),
            Self::Mixed => digest.update("Mixed"),
            Self::Int(i) => {
                digest.update("Int");
                digest.update(i.to_le_bytes());
            }
            Self::String(ref s) => {
                digest.update("String");
                digest.update(s.as_bytes());
            }
            Self::StringArray(ref a) => {
                digest.update("StringArray");
                a.digest_update(digest);
            }
            Self::MixedStringArray(ref a) => {
                digest.update("MixedStringArray");
                a.digest_update(digest);
            }
            Self::Date(ref d) => {
                digest.update("Date");
                d.to_rfc3339().digest_update(digest);
            }
            Self::Boolean(b) => {
                digest.update("Boolean");
                digest.update([b as u8]);
            }
        }
    }
}
