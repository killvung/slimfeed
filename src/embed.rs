//! Local lexical embeddings: hashed token + character-trigram vectors with a
//! small synonym expansion. No model download, no network, a few KB of RAM.
//! This is deliberately honest scope: it captures word overlap and
//! morphology, not deep semantics like a transformer embedding would.

pub const DIMS: usize = 256;

const STOPWORDS: &[&str] = &[
    "the", "a", "an", "and", "or", "of", "to", "in", "for", "with", "on", "is", "are", "how",
    "what", "why", "your", "you", "this", "that", "from", "by", "at", "as", "it", "its",
];

fn synonyms(token: &str) -> &'static [&'static str] {
    match token {
        "rustlang" => &["rust"],
        "ai" => &["artificial", "intelligence"],
        "ml" => &["machine", "learning"],
        "llm" => &["language", "model"],
        "js" => &["javascript"],
        "ts" => &["typescript"],
        "k8s" => &["kubernetes"],
        "db" => &["database"],
        "async" => &["asynchronous"],
        "asynchronous" => &["async"],
        _ => &[],
    }
}

fn hash(s: &str) -> u64 {
    // FNV-1a
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn add(vec: &mut [f32; DIMS], key: &str, weight: f32) {
    let h = hash(key);
    let idx = (h % DIMS as u64) as usize;
    let sign = if h >> 63 == 0 { 1.0 } else { -1.0 };
    vec[idx] += sign * weight;
}

/// Normalized embedding of a text. Empty/stopword-only text gives zeros.
pub fn embed(text: &str) -> [f32; DIMS] {
    let mut vec = [0f32; DIMS];
    for raw in text
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() > 1 && !STOPWORDS.contains(t))
    {
        add(&mut vec, raw, 1.0);
        for syn in synonyms(raw) {
            add(&mut vec, syn, 0.8);
        }
        // Character trigrams capture morphology: async/asynchronous share most.
        let padded = format!("^{raw}$");
        let chars: Vec<char> = padded.chars().collect();
        for window in chars.windows(3) {
            let tri: String = window.iter().collect();
            add(&mut vec, &tri, 0.35);
        }
    }
    let norm = vec.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        for x in &mut vec {
            *x /= norm;
        }
    }
    vec
}

pub fn cosine(a: &[f32; DIMS], b: &[f32; DIMS]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// Mean of signal embeddings, normalized. `None` when there is no signal.
pub fn centroid(vectors: &[[f32; DIMS]]) -> Option<[f32; DIMS]> {
    if vectors.is_empty() {
        return None;
    }
    let mut out = [0f32; DIMS];
    for v in vectors {
        for (o, x) in out.iter_mut().zip(v) {
            *o += x;
        }
    }
    let norm = out.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm == 0.0 {
        return None;
    }
    for x in &mut out {
        *x /= norm;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn similar_texts_are_closer_than_unrelated() {
        let a = embed("Rust async runtime patterns for servers");
        let b = embed("Async Rust server patterns with Tokio");
        let c = embed("Sourdough baking basics with starter");
        assert!(cosine(&a, &b) > 0.5, "similar {}", cosine(&a, &b));
        assert!(cosine(&a, &c) < 0.25, "unrelated {}", cosine(&a, &c));
    }

    #[test]
    fn synonyms_expand() {
        let q = embed("rustlang async");
        let doc = embed("Rust asynchronous runtime");
        assert!(cosine(&q, &doc) > 0.3, "{}", cosine(&q, &doc));
    }
}
