//! As datas da biblioteca: a idade relativa ("editado há 3 dias"), a data
//! completa ("2 de dezembro de 2026, 14:08") e os prazos da lixeira ("apagado
//! ontem", "some em 18 dias"). O calendário é o local, pelo deslocamento do
//! fuso; o instante "agora" vem de fora (o `WallClock`).

use daidalos_api::library::UnixMillis;
use daidalos_api::trash::TrashKind;

use super::{MessageArg, Translator};

const MILLIS_PER_MINUTE: i64 = 60_000;
const MINUTES_PER_HOUR: i64 = 60;
const MINUTES_PER_DAY: i64 = 1_440;
const DAYS_PER_WEEK: i64 = 7;
const MILLIS_PER_DAY: i64 = MILLIS_PER_MINUTE * MINUTES_PER_DAY;
const MAX_OFFSET_MINUTES: i16 = 14 * 60;

/// Os meses como o seletor do `library-full-date` os nomeia.
const MONTH_IDS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// O deslocamento do fuso local em relação ao UTC, em minutos (−14 h..=+14 h).
///
/// # Examples
///
/// ```
/// use daidalos_app::i18n::relative_time::UtcOffset;
///
/// assert_eq!(UtcOffset::from_minutes(-180)?.minutes(), -180);
/// assert!(UtcOffset::from_minutes(900).is_err());
/// # Ok::<(), daidalos_app::i18n::relative_time::UtcOffsetError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UtcOffset(i16);

impl UtcOffset {
    /// O próprio UTC.
    pub const UTC: Self = Self(0);

    /// O deslocamento em minutos; fora de −840..=840 é recusado.
    ///
    /// # Errors
    ///
    /// [`UtcOffsetError`] citando o valor quando passa de 14 horas.
    pub fn from_minutes(minutes: i16) -> Result<Self, UtcOffsetError> {
        if minutes.abs() > MAX_OFFSET_MINUTES {
            return Err(UtcOffsetError(minutes));
        }
        Ok(Self(minutes))
    }

    /// Os minutos do deslocamento.
    #[must_use]
    pub const fn minutes(self) -> i16 {
        self.0
    }
}

/// Deslocamento de fuso maior que 14 horas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("UTC offset must be -840..=840 minutes, got {0}")]
pub struct UtcOffsetError(i16);

/// O "agora" da tela: o instante e o fuso em que o calendário é lido.
///
/// # Examples
///
/// ```
/// use daidalos_api::library::UnixMillis;
/// use daidalos_app::i18n::relative_time::{LocalNow, UtcOffset};
///
/// let now = LocalNow { at: UnixMillis::new(0), offset: UtcOffset::UTC };
/// assert_eq!(now.at.get(), 0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalNow {
    /// O instante.
    pub at: UnixMillis,
    /// O fuso local.
    pub offset: UtcOffset,
}

/// Há quanto tempo, como a grade diz.
///
/// # Examples
///
/// ```
/// use daidalos_app::i18n::relative_time::RelativeAge;
///
/// assert_ne!(RelativeAge::Yesterday, RelativeAge::Days(1));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelativeAge {
    /// Menos de um minuto (ou no futuro, relógio adiantado).
    JustNow,
    /// Minutos, menos de uma hora.
    Minutes(u32),
    /// Horas, no mesmo dia do calendário.
    Hours(u32),
    /// No dia anterior do calendário.
    Yesterday,
    /// De 2 a 6 dias do calendário.
    Days(u32),
    /// De 1 a 4 semanas.
    Weeks(u32),
    /// Meses do calendário, menos de 12.
    Months(u32),
    /// Anos.
    Years(u32),
}

/// Um dia do calendário local.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CivilDate {
    year: i64,
    month: u32,
    day: u32,
}

/// A idade de `then` vista de `now`: minutos e horas pelo relógio, o resto
/// pelo calendário local.
///
/// # Examples
///
/// ```
/// use daidalos_api::library::UnixMillis;
/// use daidalos_app::i18n::relative_time::{LocalNow, RelativeAge, UtcOffset, relative_age};
///
/// let now = LocalNow { at: UnixMillis::new(61_000), offset: UtcOffset::UTC };
/// assert_eq!(relative_age(UnixMillis::new(0), now), RelativeAge::Minutes(1));
/// ```
#[must_use]
pub fn relative_age(then: UnixMillis, now: LocalNow) -> RelativeAge {
    let elapsed = now.at.get().saturating_sub(then.get()) / MILLIS_PER_MINUTE;
    if elapsed < 1 {
        return RelativeAge::JustNow;
    }
    if elapsed < MINUTES_PER_HOUR {
        return RelativeAge::Minutes(count(elapsed));
    }
    let days = local_day(now.at, now.offset) - local_day(then, now.offset);
    match days {
        ..=0 => RelativeAge::Hours(count(elapsed / MINUTES_PER_HOUR)),
        1 => RelativeAge::Yesterday,
        2..=6 => RelativeAge::Days(count(days)),
        7..=34 => RelativeAge::Weeks(count(days / DAYS_PER_WEEK)),
        _ => calendar_age(then, now),
    }
}

/// Meses (ou anos) inteiros do calendário entre as duas datas, no mínimo 1.
fn calendar_age(then: UnixMillis, now: LocalNow) -> RelativeAge {
    let from = civil_from_days(local_day(then, now.offset));
    let to = civil_from_days(local_day(now.at, now.offset));
    let month_number = |date: CivilDate| date.year * 12 + i64::from(date.month);
    let short_month = i64::from(to.day < from.day);
    let months = (month_number(to) - month_number(from) - short_month).max(1);
    if months < 12 {
        return RelativeAge::Months(count(months));
    }
    RelativeAge::Years(count(months / 12))
}

/// O texto da idade na grade: "editado há 12 minutos", "editado ontem"…
///
/// # Examples
///
/// ```
/// use daidalos_app::i18n::Translator;
/// use daidalos_app::i18n::relative_time::{RelativeAge, format_edited};
///
/// let translator = Translator::pt_br()?;
/// assert_eq!(format_edited(&translator, RelativeAge::Days(3)), "editado há 3 dias");
/// # Ok::<(), daidalos_app::i18n::I18nError>(())
/// ```
#[must_use]
pub fn format_edited(translator: &Translator, age: RelativeAge) -> String {
    let (key, amount) = match age {
        RelativeAge::JustNow => return translator.tr("library-edited-just-now"),
        RelativeAge::Yesterday => return translator.tr("library-edited-yesterday"),
        RelativeAge::Minutes(amount) => ("library-edited-minutes", amount),
        RelativeAge::Hours(amount) => ("library-edited-hours", amount),
        RelativeAge::Days(amount) => ("library-edited-days", amount),
        RelativeAge::Weeks(amount) => ("library-edited-weeks", amount),
        RelativeAge::Months(amount) => ("library-edited-months", amount),
        RelativeAge::Years(amount) => ("library-edited-years", amount),
    };
    translator.tr_with(key, &[("count", MessageArg::from(amount))])
}

/// A data completa no fuso local: "2 de dezembro de 2026, 14:08".
///
/// # Examples
///
/// ```
/// use daidalos_api::library::UnixMillis;
/// use daidalos_app::i18n::Translator;
/// use daidalos_app::i18n::relative_time::{UtcOffset, format_full_date};
///
/// let translator = Translator::pt_br()?;
/// let text = format_full_date(&translator, UnixMillis::new(0), UtcOffset::UTC);
/// assert_eq!(text, "1 de janeiro de 1970, 00:00");
/// # Ok::<(), daidalos_app::i18n::I18nError>(())
/// ```
#[must_use]
pub fn format_full_date(translator: &Translator, at: UnixMillis, offset: UtcOffset) -> String {
    let minutes = local_minutes(at, offset);
    let date = civil_from_days(minutes.div_euclid(MINUTES_PER_DAY));
    let minute_of_day = minutes.rem_euclid(MINUTES_PER_DAY);
    let time = format!(
        "{:02}:{:02}",
        minute_of_day / MINUTES_PER_HOUR,
        minute_of_day % MINUTES_PER_HOUR
    );
    let month_index = usize::try_from(date.month.saturating_sub(1)).unwrap_or_default();
    let month = MONTH_IDS.get(month_index).copied().unwrap_or(MONTH_IDS[0]);
    // Dia e ano vão como texto: o formatador de número poria "2.026".
    let args = [
        ("day", MessageArg::from(date.day.to_string())),
        ("month", MessageArg::from(month)),
        ("year", MessageArg::from(date.year.to_string())),
        ("time", MessageArg::from(time)),
    ];
    translator.tr_with("library-full-date", &args)
}

/// Quantos dias faltam até `purge_at`, arredondado para cima e nunca menos de 1.
///
/// # Examples
///
/// ```
/// use daidalos_api::library::UnixMillis;
/// use daidalos_app::i18n::relative_time::days_until;
///
/// let hour = 3_600_000;
/// assert_eq!(days_until(UnixMillis::new(23 * hour), UnixMillis::new(0)), 1);
/// ```
#[must_use]
pub fn days_until(purge_at: UnixMillis, now: UnixMillis) -> u32 {
    let left = purge_at.get().saturating_sub(now.get());
    let days = left
        .saturating_add(MILLIS_PER_DAY - 1)
        .div_euclid(MILLIS_PER_DAY);
    // O expurgo roda de hora em hora: o item vencido ainda aparece até a
    // próxima rodada, e "some em 0 dias" não diz nada.
    count(days.max(1))
}

/// Dias do calendário local desde `then`: 0 é hoje, 1 é ontem (futuro conta 0).
///
/// # Examples
///
/// ```
/// use daidalos_api::library::UnixMillis;
/// use daidalos_app::i18n::relative_time::{LocalNow, UtcOffset, calendar_days_since};
///
/// let now = LocalNow { at: UnixMillis::new(86_400_000), offset: UtcOffset::UTC };
/// assert_eq!(calendar_days_since(UnixMillis::new(0), now), 1);
/// ```
#[must_use]
pub fn calendar_days_since(then: UnixMillis, now: LocalNow) -> u32 {
    count((local_day(now.at, now.offset) - local_day(then, now.offset)).max(0))
}

/// "apagado hoje", "apagada ontem", "apagado há 12 dias" (o gênero é o do item).
///
/// # Examples
///
/// ```
/// use daidalos_api::library::UnixMillis;
/// use daidalos_api::trash::TrashKind;
/// use daidalos_app::i18n::Translator;
/// use daidalos_app::i18n::relative_time::{LocalNow, UtcOffset, format_deleted};
///
/// let translator = Translator::pt_br()?;
/// let now = LocalNow { at: UnixMillis::new(0), offset: UtcOffset::UTC };
/// let text = format_deleted(&translator, TrashKind::Folder, UnixMillis::new(0), now);
/// assert_eq!(text, "apagada hoje");
/// # Ok::<(), daidalos_app::i18n::I18nError>(())
/// ```
#[must_use]
pub fn format_deleted(
    translator: &Translator,
    kind: TrashKind,
    deleted_at: UnixMillis,
    now: LocalNow,
) -> String {
    let args = [
        ("kind", MessageArg::from(kind.as_str())),
        (
            "days",
            MessageArg::from(calendar_days_since(deleted_at, now)),
        ),
    ];
    translator.tr_with("library-trash-deleted", &args)
}

/// "some em 18 dias", ou "some amanhã" no último dia.
///
/// # Examples
///
/// ```
/// use daidalos_api::library::UnixMillis;
/// use daidalos_app::i18n::Translator;
/// use daidalos_app::i18n::relative_time::format_purge_in;
///
/// let translator = Translator::pt_br()?;
/// let text = format_purge_in(&translator, UnixMillis::new(0), UnixMillis::new(0));
/// assert_eq!(text, "some amanhã");
/// # Ok::<(), daidalos_app::i18n::I18nError>(())
/// ```
#[must_use]
pub fn format_purge_in(translator: &Translator, purge_at: UnixMillis, now: UnixMillis) -> String {
    let days = days_until(purge_at, now);
    translator.tr_with(
        "library-trash-purge-in",
        &[("days", MessageArg::from(days))],
    )
}

fn local_minutes(at: UnixMillis, offset: UtcOffset) -> i64 {
    at.get().div_euclid(MILLIS_PER_MINUTE) + i64::from(offset.minutes())
}

fn local_day(at: UnixMillis, offset: UtcOffset) -> i64 {
    local_minutes(at, offset).div_euclid(MINUTES_PER_DAY)
}

fn count(amount: i64) -> u32 {
    u32::try_from(amount).unwrap_or(u32::MAX)
}

/// Dias desde 1970-01-01 → data do calendário gregoriano (o algoritmo
/// `civil_from_days` de Howard Hinnant; o ano começa em março).
fn civil_from_days(days: i64) -> CivilDate {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * march_month + 2) / 5 + 1;
    let month = if march_month < 10 {
        march_month + 3
    } else {
        march_month - 9
    };
    CivilDate {
        year: year_of_era + era * 400 + i64::from(month <= 2),
        month: u32::try_from(month).unwrap_or(1),
        day: u32::try_from(day).unwrap_or(1),
    }
}

#[cfg(test)]
mod tests;
