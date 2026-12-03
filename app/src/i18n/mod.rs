//! Textos da interface pelo Fluent, pt-BR por omissão. O único lugar do app que
//! importa `fluent-bundle`: as telas pedem o texto ao [`Translator`] pela chave.

pub mod number;
pub mod relative_time;

use std::fmt;
use std::rc::Rc;

use dioxus::prelude::use_context;
use fluent_bundle::{FluentArgs, FluentBundle, FluentResource, FluentValue};
use unic_langid::LanguageIdentifier;

const PT_BR: &str = "pt-BR";
/// Teto de casas decimais quando a mensagem não diz quantas quer.
const MAX_FRACTION_DIGITS: u8 = 6;

/// Um arquivo `.ftl` embutido no binário, com o caminho para citar no erro.
struct FtlSource {
    path: &'static str,
    text: &'static str,
}

const PT_BR_SOURCES: &[FtlSource] = &[
    FtlSource {
        path: "app/src/i18n/pt-BR/editor.ftl",
        text: include_str!("pt-BR/editor.ftl"),
    },
    FtlSource {
        path: "app/src/i18n/pt-BR/auth.ftl",
        text: include_str!("pt-BR/auth.ftl"),
    },
    FtlSource {
        path: "app/src/i18n/pt-BR/window.ftl",
        text: include_str!("pt-BR/window.ftl"),
    },
    FtlSource {
        path: "app/src/i18n/pt-BR/library.ftl",
        text: include_str!("pt-BR/library.ftl"),
    },
];

/// Valor que uma mensagem interpola (`{ $value }`). Número passa pelo
/// formatador pt-BR de [`number`].
///
/// # Examples
///
/// ```
/// use daidalos_app::i18n::MessageArg;
///
/// assert_eq!(MessageArg::from(140), MessageArg::Number(140.0));
/// assert_eq!(MessageArg::from("W"), MessageArg::Text("W".to_owned()));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum MessageArg {
    /// Texto inserido como está.
    Text(String),
    /// Número formatado em pt-BR (`1.680`, `0,02`, `−4`).
    Number(f64),
}

impl From<&str> for MessageArg {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<String> for MessageArg {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<f64> for MessageArg {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}

impl From<f32> for MessageArg {
    fn from(value: f32) -> Self {
        Self::Number(f64::from(value))
    }
}

impl From<i32> for MessageArg {
    fn from(value: i32) -> Self {
        Self::Number(f64::from(value))
    }
}

impl From<u32> for MessageArg {
    fn from(value: u32) -> Self {
        Self::Number(f64::from(value))
    }
}

/// Falha ao montar o bundle do Fluent, citando o idioma ou o arquivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum I18nError {
    /// O identificador de idioma não é BCP 47.
    Locale(String),
    /// O `.ftl` não passou no parser.
    Parse {
        /// Caminho do arquivo no repositório.
        path: &'static str,
        /// Mensagens do parser, uma por erro.
        messages: Vec<String>,
    },
    /// O `.ftl` repete uma chave já carregada ou a função já existe.
    Bundle {
        /// Caminho do arquivo no repositório.
        path: &'static str,
        /// Mensagens do bundle, uma por erro.
        messages: Vec<String>,
    },
}

impl fmt::Display for I18nError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Locale(locale) => {
                write!(
                    formatter,
                    "locale must be a BCP 47 tag like pt-BR, got {locale:?}"
                )
            }
            Self::Parse { path, messages } => {
                write!(
                    formatter,
                    "{path} must be valid FTL: {}",
                    messages.join("; ")
                )
            }
            Self::Bundle { path, messages } => {
                write!(
                    formatter,
                    "{path} must not repeat a loaded id: {}",
                    messages.join("; ")
                )
            }
        }
    }
}

impl std::error::Error for I18nError {}

/// Os textos da interface num idioma. Barato de clonar: vai no contexto do
/// Dioxus e cada componente pega o seu com [`use_translator`].
///
/// # Examples
///
/// ```
/// use daidalos_app::i18n::Translator;
///
/// let translator = Translator::pt_br()?;
/// assert_eq!(translator.tr("editor-untitled-map"), "Mapa sem nome");
/// assert_eq!(translator.tr_with("editor-zoom-percent", &[("value", 140.into())]), "140 %");
/// # Ok::<(), daidalos_app::i18n::I18nError>(())
/// ```
#[derive(Clone)]
pub struct Translator {
    bundle: Rc<FluentBundle<FluentResource>>,
}

impl Translator {
    /// Monta o bundle pt-BR com todos os `.ftl` embutidos.
    ///
    /// # Errors
    ///
    /// [`I18nError`] quando um `.ftl` não passa no parser ou repete uma chave.
    pub fn pt_br() -> Result<Self, I18nError> {
        Self::from_sources(PT_BR, PT_BR_SOURCES)
    }

    fn from_sources(locale: &str, sources: &[FtlSource]) -> Result<Self, I18nError> {
        let language: LanguageIdentifier = locale
            .parse()
            .map_err(|_| I18nError::Locale(locale.to_owned()))?;
        let mut bundle = FluentBundle::new(vec![language]);
        // Sem os marcadores de isolamento bidi: "140 %" sai limpo no texto e no SSR.
        bundle.set_use_isolating(false);
        bundle.set_formatter(Some(format_fluent_number));
        bundle.add_builtins().map_err(|error| I18nError::Bundle {
            path: "NUMBER",
            messages: vec![error.to_string()],
        })?;
        for source in sources {
            add_source(&mut bundle, source)?;
        }
        Ok(Self {
            bundle: Rc::new(bundle),
        })
    }

    /// O texto da chave. Chave inexistente devolve a própria chave e registra
    /// um `warn` citando-a, para a tela nunca ficar vazia.
    #[must_use]
    pub fn tr(&self, key: &str) -> String {
        self.format(key, None)
    }

    /// O texto da chave com os argumentos interpolados.
    #[must_use]
    pub fn tr_with(&self, key: &str, args: &[(&str, MessageArg)]) -> String {
        let fluent_args: FluentArgs = args
            .iter()
            .map(|(name, value)| (*name, fluent_value(value)))
            .collect();
        self.format(key, Some(&fluent_args))
    }

    fn format(&self, key: &str, args: Option<&FluentArgs>) -> String {
        let Some(pattern) = self
            .bundle
            .get_message(key)
            .and_then(|message| message.value())
        else {
            return missing_message(key);
        };
        let mut errors = Vec::new();
        let text = self.bundle.format_pattern(pattern, args, &mut errors);
        if !errors.is_empty() {
            warn_format_errors(key, &errors);
        }
        text.into_owned()
    }
}

fn missing_message(key: &str) -> String {
    tracing::warn!(key, "Fluent message not found; showing the key instead");
    key.to_owned()
}

fn warn_format_errors(key: &str, errors: &[fluent_bundle::FluentError]) {
    tracing::warn!(key, ?errors, "Fluent message formatted with errors");
}

/// O [`Translator`] posto no contexto pela raiz de composição (`main.rs`).
#[must_use]
pub fn use_translator() -> Translator {
    use_context::<Translator>()
}

fn add_source(
    bundle: &mut FluentBundle<FluentResource>,
    source: &FtlSource,
) -> Result<(), I18nError> {
    let resource = parse_source(source)?;
    bundle
        .add_resource(resource)
        .map_err(|errors| I18nError::Bundle {
            path: source.path,
            messages: errors.iter().map(ToString::to_string).collect(),
        })
}

fn parse_source(source: &FtlSource) -> Result<FluentResource, I18nError> {
    FluentResource::try_new(source.text.to_owned()).map_err(|(_, errors)| I18nError::Parse {
        path: source.path,
        messages: errors.iter().map(ToString::to_string).collect(),
    })
}

fn fluent_value(arg: &MessageArg) -> FluentValue<'static> {
    match arg {
        MessageArg::Text(text) => FluentValue::from(text.clone()),
        MessageArg::Number(value) => FluentValue::from(*value),
    }
}

/// Formatador do bundle: todo número de mensagem sai em pt-BR.
fn format_fluent_number<M>(value: &FluentValue, _memoizer: &M) -> Option<String> {
    let FluentValue::Number(number) = value else {
        return None;
    };
    let options = &number.options;
    let natural = number::natural_fraction_digits(number.value, MAX_FRACTION_DIGITS);
    let maximum = fraction_limit(options.maximum_fraction_digits, MAX_FRACTION_DIGITS);
    let minimum = fraction_limit(options.minimum_fraction_digits, 0);
    let digits = natural.min(maximum).max(minimum);
    Some(number::format_number(number.value, digits))
}

fn fraction_limit(option: Option<usize>, absent: u8) -> u8 {
    option.map_or(absent, |digits| {
        u8::try_from(digits).map_or(MAX_FRACTION_DIGITS, |digits| {
            digits.min(MAX_FRACTION_DIGITS)
        })
    })
}

/// Captura do log para os testes de qualquer tela conferirem que nenhuma chave
/// do Fluent faltou.
#[cfg(test)]
pub(crate) mod recording {
    use std::fmt::{self, Write as _};
    use std::sync::{Arc, Mutex};

    use tracing::field::{Field, Visit};
    use tracing::span::{Attributes, Id, Record};
    use tracing::{Event, Metadata, Subscriber};

    /// Guarda cada evento como `"LEVEL campo=valor ..."` para o teste conferir o log.
    #[derive(Clone, Default)]
    pub(crate) struct RecordingSubscriber {
        pub(crate) events: Arc<Mutex<Vec<String>>>,
    }

    impl RecordingSubscriber {
        /// Roda `work` com este subscriber e devolve o resultado e os eventos.
        pub(crate) fn capture<T>(work: impl FnOnce() -> T) -> (T, Vec<String>) {
            let subscriber = Self::default();
            let output = tracing::subscriber::with_default(subscriber.clone(), work);
            let events = subscriber
                .events
                .lock()
                .expect("the closure has returned")
                .clone();
            (output, events)
        }
    }

    struct FieldWriter<'a>(&'a mut String);

    impl Visit for FieldWriter<'_> {
        fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
            // Escrever numa String nunca falha.
            write!(self.0, " {}={value:?}", field.name()).ok();
        }
    }

    impl Subscriber for RecordingSubscriber {
        fn enabled(&self, _metadata: &Metadata<'_>) -> bool {
            true
        }
        fn new_span(&self, _span: &Attributes<'_>) -> Id {
            Id::from_u64(1)
        }
        fn record(&self, _span: &Id, _values: &Record<'_>) {}
        fn record_follows_from(&self, _span: &Id, _follows: &Id) {}
        fn event(&self, event: &Event<'_>) {
            let mut line = event.metadata().level().to_string();
            event.record(&mut FieldWriter(&mut line));
            self.events
                .lock()
                .expect("no test panics while holding it")
                .push(line);
        }
        fn enter(&self, _span: &Id) {}
        fn exit(&self, _span: &Id) {}
    }
}

#[cfg(test)]
mod tests {
    use dioxus::prelude::*;
    use tracing::Level;

    use super::recording::RecordingSubscriber;
    use super::*;

    fn translator() -> Translator {
        Translator::pt_br().expect("the embedded pt-BR files load")
    }

    #[test]
    fn known_key_returns_the_pt_br_text() {
        assert_eq!(translator().tr("editor-untitled-map"), "Mapa sem nome");
    }

    #[test]
    fn auth_screens_texts_are_loaded() {
        assert_eq!(translator().tr("auth-submit-busy"), "Entrando…");
    }

    #[test]
    fn missing_key_returns_the_key_and_warns_citing_it() {
        let (text, events) =
            RecordingSubscriber::capture(|| translator().tr("editor-does-not-exist"));
        assert_eq!(text, "editor-does-not-exist");
        assert!(
            events
                .iter()
                .any(|line| line.starts_with(Level::WARN.as_str())
                    && line.contains("key=\"editor-does-not-exist\"")),
            "expected a WARN citing the key, got {events:?}"
        );
    }

    #[test]
    fn argument_is_interpolated() {
        let text = translator().tr_with("editor-zoom-percent", &[("value", 140.into())]);
        assert_eq!(text, "140 %");
    }

    #[test]
    fn numbers_in_messages_use_the_pt_br_format() {
        let translator = translator();
        let cursor =
            translator.tr_with("editor-cursor-cell", &[("x", 3.into()), ("y", (-1).into())]);
        assert_eq!(cursor, "x 3 · y \u{2212}1");
        let thickness =
            translator.tr_with("editor-grid-thickness-value", &[("cells", 0.02.into())]);
        assert_eq!(thickness, "0,02 célula");
        let rate = translator.tr_with(
            "editor-frame-rate",
            &[("fps", 58.into()), ("frame-ms", 17.25.into())],
        );
        assert_eq!(rate, "58 fps · 17,3 ms");
    }

    #[test]
    fn every_embedded_ftl_parses() {
        for source in PT_BR_SOURCES {
            assert_eq!(parse_source(source).err(), None, "{}", source.path);
        }
    }

    #[test]
    fn invalid_ftl_fails_citing_the_file() {
        let broken = [FtlSource {
            path: "broken.ftl",
            text: "editor-oops = { $",
        }];
        let error = Translator::from_sources(PT_BR, &broken)
            .err()
            .expect("broken FTL must not load");
        assert!(
            error
                .to_string()
                .starts_with("broken.ftl must be valid FTL"),
            "{error}"
        );
    }

    #[test]
    fn repeated_id_fails_citing_the_file() {
        let sources = [
            FtlSource {
                path: "first.ftl",
                text: "same-id = a\n",
            },
            FtlSource {
                path: "second.ftl",
                text: "same-id = b\n",
            },
        ];
        let error = Translator::from_sources(PT_BR, &sources)
            .err()
            .expect("a repeated id must not load");
        assert!(error.to_string().starts_with("second.ftl"), "{error}");
        assert!(error.to_string().contains("same-id"), "{error}");
    }

    #[test]
    fn invalid_locale_is_cited() {
        let error = Translator::from_sources("not a locale", &[])
            .err()
            .expect("an invalid locale must not load");
        assert!(error.to_string().contains("\"not a locale\""), "{error}");
    }

    #[component]
    fn UntitledMapTitle() -> Element {
        let translator = use_translator();
        rsx! { h1 { {translator.tr("editor-untitled-map")} } }
    }

    #[component]
    fn TranslatorRoot() -> Element {
        use_context_provider(translator);
        rsx! { UntitledMapTitle {} }
    }

    #[test]
    fn component_reads_the_translator_from_context() {
        let mut dom = VirtualDom::new(TranslatorRoot);
        dom.rebuild_in_place();
        assert_eq!(dioxus_ssr::render(&dom), "<h1>Mapa sem nome</h1>");
    }
}
