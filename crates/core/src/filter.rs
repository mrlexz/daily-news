use crate::urls::domain;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

/// Từ khóa đủ rõ để đứng một mình.
static STRONG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?ix)\b(
            LLMs? | SLMs? | VLMs? | (Chat)?GPTs? | (Chat)?GPT-?[\w.]+ | OpenAI | Anthropic | Claude | DeepSeek | Qwen[\w.]*
          | DeepMind | Hugging\s?Face | Ollama | llama\.?cpp | vLLM | LangChain | PyTorch | TensorFlow
          | Midjourney | Stable\sDiffusion | NotebookLM | Perplexity | xAI | Grok | Codex
          | (Opus|Sonnet|Haiku|Fable|Astra)\s\d[\w.]* | \d[\d.]*-Astra | Antigravity | agent\sskills?
          | agentic | RLHF | AGI | GenAI | OpenRouter | Kimi\sK\d[\w.]* | GLM-?\d[\w.]*
          | artificial\s(general\s)?intelligence | machine\slearning | deep\slearning | reinforcement\slearning
          | (deep\s|artificial\s)?neural\snet(work)?s? | (large\s)?language\smodels? | foundation\smodels?
          | generative\smodels? | diffusion\smodels? | vibe[\s-]cod(e|ed|ing) | prompt\s(engineering|injection)
          | context\s(window|engineering) | model\scontext\sprotocol | retrieval[\s-]augmented | coding\sagents?
        )\b",
    )
    .unwrap()
});

/// Phân biệt hoa thường: "AI" là trí tuệ nhân tạo, "ai" trong "j'ai" thì không.
static ACRONYM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(AIs?|A\.I\.|MCP|RAG)(\b|\W|$)").unwrap());

/// Từ nhiều nghĩa: cần ít nhất hai từ khác nhau, ví dụ "Gemini" + "model".
static WEAK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(agents?|gemini|mistral|llama|gemma|copilot|cursor|transformers?|diffusion|frontier|chats?|attention|inference|embeddings?|fine-?tun(?:e|ed|ing)|benchmarks?|weights|tokens?|tokenizers?|prompts?|chatbots?|models?|reasoning|robots?|nvidia|gpus?|cuda)\b",
    )
    .unwrap()
});

const AI_DOMAINS: &[&str] = &[
    "openai.com", "anthropic.com", "claude.com", "claude.ai", "huggingface.co", "deepmind.google",
    "deepmind.com", "mistral.ai", "x.ai", "deepseek.com", "qwen.ai", "ai.meta.com", "ai.google.dev",
    "ollama.com", "cursor.com", "perplexity.ai", "openrouter.ai", "kimi.ai", "antigravity.google",
];

/// Tổ chức GitHub chuyên về AI: repo của họ có tên không nói lên điều đó.
const AI_GITHUB_ORGS: &[&str] = &["anthropics", "openai", "deepseek-ai", "huggingface", "qwenlm", "mistralai", "ggml-org"];

pub fn is_ai(title: &str, url: Option<&str>) -> bool {
    if STRONG.is_match(title) || ACRONYM.is_match(title) {
        return true;
    }
    if let Some(d) = url.and_then(domain) {
        if AI_DOMAINS.iter().any(|a| d == *a || d.strip_suffix(a).is_some_and(|p| p.ends_with('.'))) {
            return true;
        }
        let org = url.and_then(|u| u.split_once("github.com/")).and_then(|(_, p)| p.split('/').next());
        if d == "github.com" && org.is_some_and(|o| AI_GITHUB_ORGS.contains(&o.to_lowercase().as_str())) {
            return true;
        }
    }
    let mut weak: Vec<String> = WEAK
        .find_iter(title)
        .map(|m| m.as_str().to_lowercase().trim_end_matches('s').to_string())
        .collect();
    weak.sort();
    weak.dedup();
    weak.len() >= 2
}

/// Bộ lọc AI cộng với từ khóa riêng của người dùng.
#[derive(Debug, Default)]
pub struct Filter {
    include: Vec<Regex>,
    exclude: Vec<Regex>,
    /// Chỉ nhận các nguồn này; `None` là nhận mọi nguồn.
    sources: Option<HashSet<String>>,
}

impl Filter {
    pub fn new(include: &[String], exclude: &[String]) -> Self {
        let compile = |words: &[String]| {
            words
                .iter()
                .filter_map(|w| Regex::new(&format!(r"(?i)(^|\W){}(\W|$)", regex::escape(w))).ok())
                .collect()
        };
        Self { include: compile(include), exclude: compile(exclude), sources: None }
    }

    pub fn from_sources(mut self, ids: HashSet<String>) -> Self {
        self.sources = Some(ids);
        self
    }

    pub fn allows_source(&self, id: &str) -> bool {
        self.sources.as_ref().is_none_or(|s| s.contains(id))
    }

    /// Chỉ dùng để hỏi `follows` cho một từ.
    pub fn only(word: &str) -> Self {
        Self::new(&[word.to_string()], &[])
    }

    pub fn follows(&self, title: &str) -> bool {
        self.include.iter().any(|r| r.is_match(title))
    }

    /// Từ khóa ẩn thắng mọi điều kiện khác.
    pub fn accepts(&self, title: &str, url: Option<&str>, trusted: bool) -> bool {
        let hit = |list: &[Regex]| list.iter().any(|r| r.is_match(title));
        !hit(&self.exclude) && (trusted || hit(&self.include) || is_ai(title, url))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_ai_stories() {
        for t in [
            "DeepSeek prices may be causing Anthropic to influence government regulations",
            "Upload your agent logs to accelerate open-source LLM research",
            "GPT‑Ada helps physicists make progress on decades-old problems",
            "GPT-4o is slow today",
            "Show HN: My AI-powered garden",
            "Is AI?",
            "Gemini 3 model weights leaked",
            "Vibe coding a compiler",
            "An MCP server for Postgres",
            "There's currently no reason to use Fable 5.2 or Opus 5.5",
            "Google got Gemini back to the frontier",
            "Kimi K3.2 Flash",
        ] {
            assert!(is_ai(t, None), "{t}");
        }
        assert!(is_ai("Introducing something new", Some("https://www.anthropic.com/news/x")));
        assert!(is_ai("3FS: Distributed Filesystem", Some("https://github.com/deepseek-ai/3fs")));
        assert!(is_ai("Release notes", Some("https://docs.mistral.ai/x")));
    }

    #[test]
    fn user_keywords_extend_and_override() {
        let f = Filter::new(&["Rust".into(), "C++".into()], &["crypto".into()]);
        assert!(f.accepts("Why rust is fast", None, false));
        assert!(f.accepts("Modern C++ tips", None, false));
        assert!(f.accepts("New LLM", None, false));
        assert!(!f.accepts("Trust in software", None, false));
        assert!(!f.accepts("AI crypto in Rust", None, true));
        assert!(f.accepts("Quarterly update", None, true));
    }

    #[test]
    fn rejects_everything_else() {
        for t in [
            "Real estate agents are suing Zillow",
            "Gemini spacecraft restored",
            "Ce que j'ai appris",
            "Air traffic control in Dubai",
            "Electrical transformers are in short supply",
            "Postgres 19 released",
            "Mistral winds and wildfire",
            "Rust storage engines",
            "Magnum Opus of a painter",
        ] {
            assert!(!is_ai(t, None), "{t}");
        }
        assert!(!is_ai("Hello", Some("https://notopenai.com/")));
    }
}
