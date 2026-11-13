//! Streaming cardinality checks run before glTF's typed vectors or canonical mesh vectors allocate.
use anyhow::{Context, Result};
use serde::de::{self, DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use std::fmt;
struct Budget {
    remaining: usize,
}
struct ValueSeed<'a> {
    budget: &'a mut Budget,
    depth: usize,
}
impl<'de> DeserializeSeed<'de> for ValueSeed<'_> {
    type Value = ();
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> std::result::Result<(), D::Error> {
        if self.budget.remaining == 0 || self.depth > 64 {
            return Err(de::Error::custom("ASSET_LIMIT: JSON cardinality/depth"));
        }
        self.budget.remaining -= 1;
        d.deserialize_any(self)
    }
}
impl<'de> Visitor<'de> for ValueSeed<'_> {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("bounded JSON")
    }
    fn visit_bool<E: de::Error>(self, _: bool) -> std::result::Result<(), E> {
        Ok(())
    }
    fn visit_i64<E: de::Error>(self, _: i64) -> std::result::Result<(), E> {
        Ok(())
    }
    fn visit_u64<E: de::Error>(self, _: u64) -> std::result::Result<(), E> {
        Ok(())
    }
    fn visit_f64<E: de::Error>(self, _: f64) -> std::result::Result<(), E> {
        Ok(())
    }
    fn visit_str<E: de::Error>(self, _: &str) -> std::result::Result<(), E> {
        Ok(())
    }
    fn visit_unit<E: de::Error>(self) -> std::result::Result<(), E> {
        Ok(())
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> std::result::Result<(), A::Error> {
        let mut count = 0;
        while let Some(()) = seq.next_element_seed(ValueSeed {
            budget: self.budget,
            depth: self.depth + 1,
        })? {
            count += 1;
            if count > 20000 {
                return Err(de::Error::custom("ASSET_LIMIT: JSON array count"));
            }
        }
        Ok(())
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> std::result::Result<(), A::Error> {
        let mut count = 0;
        while let Some(key) = map.next_key::<String>()? {
            count += 1;
            if count > 512 || key.len() > 256 {
                return Err(de::Error::custom("ASSET_LIMIT: JSON map keys"));
            }
            map.next_value_seed(ValueSeed {
                budget: self.budget,
                depth: self.depth + 1,
            })?;
        }
        Ok(())
    }
}
pub fn gltf(bytes: &[u8]) -> Result<()> {
    let mut budget = Budget { remaining: 500000 };
    let check = |json: &[u8], budget: &mut Budget| -> Result<()> {
        let mut parser = serde_json::Deserializer::from_slice(json);
        ValueSeed { budget, depth: 0 }
            .deserialize(&mut parser)
            .context("ASSET_LIMIT: glTF JSON preflight")?;
        parser.end()?;
        Ok(())
    };
    if bytes.starts_with(b"glTF") {
        let glb = gltf::binary::Glb::from_slice(bytes)?;
        check(&glb.json, &mut budget)
    } else {
        check(bytes, &mut budget)
    }
}
struct CountSeed(usize);
impl<'de> DeserializeSeed<'de> for CountSeed {
    type Value = ();
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> std::result::Result<(), D::Error> {
        d.deserialize_seq(self)
    }
}
impl<'de> Visitor<'de> for CountSeed {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("bounded resource array")
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> std::result::Result<(), A::Error> {
        let mut count = 0;
        while seq.next_element::<IgnoredAny>()?.is_some() {
            count += 1;
            if count > self.0 {
                return Err(de::Error::custom(
                    "ASSET_LIMIT: canonical resource array count",
                ));
            }
        }
        Ok(())
    }
}
struct ModelVisitor;
impl<'de> Visitor<'de> for ModelVisitor {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("canonical model object")
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> std::result::Result<(), A::Error> {
        while let Some(key) = map.next_key::<String>()? {
            let max = match key.as_str() {
                "vertices" => Some(crate::MAX_VERTICES),
                "indices" => Some(crate::MAX_INDICES),
                "materials" => Some(256),
                "textures" => Some(128),
                "primitives" => Some(4096),
                _ => None,
            };
            if let Some(max) = max {
                map.next_value_seed(CountSeed(max))?;
            } else {
                map.next_value::<IgnoredAny>()?;
            }
        }
        Ok(())
    }
}
pub fn model(bytes: &[u8]) -> Result<()> {
    let mut parser = serde_json::Deserializer::from_slice(bytes);
    parser
        .deserialize_map(ModelVisitor)
        .context("ASSET_LIMIT: model JSON preflight")?;
    parser.end()?;
    Ok(())
}
