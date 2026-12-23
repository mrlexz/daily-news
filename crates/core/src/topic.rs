//! Phân chủ đề và nhận diện tên (hãng, sản phẩm) bằng luật, để giải thích được và chạy tức thì.

use crate::urls::domain;
use regex::Regex;
use serde::Serialize;
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Topic {
    Model,
    Tool,
    Research,
    Policy,
    #[default]
    Talk,
}

impl Topic {
    pub fn label(self) -> &'static str {
        match self {
            Topic::Model => "Model",
            Topic::Tool => "Công cụ",
            Topic::Research => "Nghiên cứu",
            Topic::Policy => "Chính sách",
            Topic::Talk => "Thảo luận",
        }
    }
}

struct Rule {
    topic: Topic,
    weight: i32,
    pattern: Regex,
}

/// Thứ tự chủ đề cũng là thứ tự ưu tiên khi bằng điểm.
static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    use Topic::*;
    let rule = |topic, weight, pattern: &str| Rule { topic, weight, pattern: Regex::new(&format!("(?i){pattern}")).unwrap() };
    vec![
        rule(Policy, 3, r"\b(regulat\w*|laws?|lawsuits?|sue[sd]?|suing|courts?|congress|senat\w+|governments?|legislat\w*|copyright\w*|antitrust|veto\w*|rules|ban(s|ned)?|military|pentagon|consent|surveillance|white house|takeover|data retention|safeguards?|prohibits?|mandatory|refus(es|als?)|blocks?|legal|risks?|train(ing)? (on|llms on))\b"),
        rule(Policy, 2, r"\b(safety|privacy|trust|danger|malicious|vulnerab\w*|cybersecurity|polic(y|ies)|constitution|jobs|workers|climate|ethic\w*|society|hospitals?|schools?|pirated|ceo|governed|censor\w*)\b"),
        rule(Tool, 4, r"^show hn\b"),
        rule(Tool, 2, r"\b(mcp|sdk|api|cli|plugins?|extensions?|editor|ide|library|framework|self-hosted|open[- ]source[d]?|terminal|workflow|toolkit|skills?|claude code|codex|cursor|copilot|antigravity|app|assistant|sandbox|compiler)\b"),
        rule(Tool, 1, r"\b(agents?|tool(s|ing)?|coding|build(ing)?|local(ly)?|postgres|browser)\b"),
        rule(Model, 3, r"\b(gpt|claude|opus|sonnet|haiku|fable|gemini|gemma|qwen|kimi|glm|llama|mistral|deepseek|grok|phi|nemotron|astra)[\s-]?[kv]?\d|\b\d[\d.]*-astra\b"),
        rule(Model, 2, r"\b(open[- ]weights?|weights|\d+(\.\d+)?b\b|parameters|leaderboard|model card|frontier|new model|flash|token prices?|tokenizer)"),
        rule(Model, 1, r"\b(models?|llms?|launch\w*|releas\w*|introduc\w*|benchmarks?|pricing|prices?)\b"),
        rule(Research, 3, r"\b(papers?|arxiv|stud(y|ies)|theorems?|mathemat\w*|physic\w*|researchers?|scientists?|interpretability|neurips|icml|peer[- ]review\w*)\b|\[pdf\]"),
        rule(Research, 2, r"\b(research|neural net\w*|transformers?|reinforcement learning|training|distill\w*|attention|embeddings?|evaluat\w*|alignment|diffusion|recurrent|self-supervised|quantiz\w*)\b"),
        rule(Talk, 4, r"^(ask|tell) hn\b"),
        rule(Talk, 2, r"\b(i|i'm|i’m|my|please|stop|why|opinion|canceling|worship\w*|hate|love|hype|bubble)\b"),
        rule(Talk, 1, r"\b(you|your|we|should|how|what|who)\b"),
    ]
});

const SITES: &[(&str, Topic, i32)] = &[
    ("arxiv.org", Topic::Research, 5),
    ("nature.com", Topic::Research, 3),
    ("openreview.net", Topic::Research, 5),
    ("quantamagazine.org", Topic::Research, 3),
    ("github.com", Topic::Tool, 2),
    ("huggingface.co", Topic::Model, 2),
    ("eff.org", Topic::Policy, 3),
    ("politico.com", Topic::Policy, 3),
];

pub fn classify(title: &str, url: Option<&str>) -> Topic {
    const ORDER: [Topic; 5] = [Topic::Policy, Topic::Research, Topic::Model, Topic::Tool, Topic::Talk];
    let site = url.and_then(domain);
    let score = |t: Topic| -> i32 {
        let words: i32 = RULES.iter().filter(|r| r.topic == t && r.pattern.is_match(title)).map(|r| r.weight).sum();
        let host: i32 = SITES.iter().filter(|(d, st, _)| *st == t && site.as_deref() == Some(d)).map(|s| s.2).sum();
        words + host
    };
    let mut best = (Topic::Talk, 0);
    for t in ORDER {
        let s = score(t);
        if s > best.1 {
            best = (t, s);
        }
    }
    best.0
}

static NAMES: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    [
        ("Claude", r"claude|anthropic|opus \d|sonnet \d|haiku \d|fable \d"),
        ("OpenAI", r"openai|(chat)?gpt\S*|codex|sora"),
        ("Google", r"gemini|gemma|deepmind|google|antigravity|notebooklm"),
        ("Mistral", r"mistral"),
        ("DeepSeek", r"deepseek"),
        ("Qwen", r"qwen\S*"),
        ("Kimi", r"kimi"),
        ("Meta", r"meta|llama"),
        ("xAI", r"xai|grok"),
        ("Nvidia", r"nvidia|cuda|nemotron"),
        ("Microsoft", r"microsoft|copilot"),
        ("Apple", r"apple"),
        ("Hugging Face", r"hugging ?face"),
        ("Cursor", r"cursor"),
        ("MCP", r"mcp"),
        ("agent", r"agents?|agentic"),
    ]
    .into_iter()
    .map(|(n, p)| (n, Regex::new(&format!(r"(?i)\b({p})\b")).unwrap()))
    .collect()
});

/// Tên xuất hiện trong tiêu đề, theo thứ tự xuất hiện.
pub fn names(title: &str) -> Vec<&'static str> {
    let mut found: Vec<(usize, &'static str)> =
        NAMES.iter().filter_map(|(n, r)| r.find(title).map(|m| (m.start(), *n))).collect();
    found.sort();
    found.into_iter().map(|(_, n)| n).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_real_titles() {
        use Topic::*;
        for (want, title, url) in [
            (Policy, "DeepSeek prices may be causing Anthropic to influence government regulations", ""),
            (Policy, "I do not consent to be governed by AI corporations", ""),
            (Policy, "Claude Opus 5.6 requires data retention by default", "https://support.claude.com/x"),
            (Policy, "Opus 5.6 blocks any research in number theory", ""),
            (Model, "6.3-Astra can play vinyl records", ""),
            (Model, "Opus 5.6 and Sonnet 5.6", "https://www.anthropic.com/x"),
            (Model, "Kimi K3.2 Flash", "https://www.kimi.ai/x"),
            (Model, "Google got Gemini back to the frontier", "https://blog.google/x"),
            (Tool, "Show HN: Shelp – open-source AI terminal assistant runs on CPU", "https://github.com/x"),
            (Research, "Mixture-of-Loops Transformer", "https://arxiv.org/abs/1"),
            (Research, "Recurrent Neural Networks Are Making a Comeback", ""),
            (Talk, "Ask HN: Are you going to stop using Claude at work?", ""),
            (Talk, "I'm canceling my Anthropic Max subscription", ""),
            (Talk, "Something else entirely", ""),
        ] {
            assert_eq!(classify(title, Some(url)), want, "{title}");
        }
    }

    #[test]
    fn finds_names_in_order() {
        assert_eq!(names("DeepSeek prices and Anthropic's Claude"), ["DeepSeek", "Claude"]);
        assert_eq!(names("Metadata for pineapples"), Vec::<&str>::new());
    }
}
