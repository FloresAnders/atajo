use std::cell::RefCell;
use std::ffi::c_void;

use atajo_platform::{PlatformError, WordCheck};
use windows::core::{HSTRING, PWSTR};
use windows::Win32::Globalization::{
    IEnumSpellingError, ISpellChecker, ISpellCheckerFactory, ISpellingError, SpellCheckerFactory,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IEnumString,
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};

const PREFERRED_LANGUAGES: [&str; 3] = ["es-cr", "es-419", "es-es"];

struct ComGuard {
    owns: bool,
}

impl ComGuard {
    fn init() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self { owns: hr.is_ok() }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.owns {
            unsafe { CoUninitialize() };
        }
    }
}

struct SpellState {
    checker: ISpellChecker,
    _com: ComGuard,
}

thread_local! {
    static STATE: RefCell<Option<SpellState>> = const { RefCell::new(None) };
}

pub fn check_word(word: &str) -> Result<WordCheck, PlatformError> {
    with_checker(|checker| {
        let wide = HSTRING::from(word);
        let errors = unsafe { checker.Check(&wide) }
            .map_err(|err| PlatformError::new(format!("No pude revisar la ortografía: {err}")))?;
        if !has_error(&errors) {
            return Ok(WordCheck {
                misspelled: false,
                suggestions: Vec::new(),
            });
        }
        let suggestions = unsafe { checker.Suggest(&wide) }
            .map_err(|err| PlatformError::new(format!("No pude pedir sugerencias: {err}")))?;
        Ok(WordCheck {
            misspelled: true,
            suggestions: collect_strings(&suggestions),
        })
    })
}

#[cfg(test)]
fn installed_languages() -> Result<Vec<String>, PlatformError> {
    let _com = ComGuard::init();
    let factory = create_factory()?;
    read_languages(&factory)
}

fn with_checker<T>(
    work: impl FnOnce(&ISpellChecker) -> Result<T, PlatformError>,
) -> Result<T, PlatformError> {
    STATE.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = Some(open_checker()?);
        }
        let checker = &slot
            .as_ref()
            .ok_or_else(|| PlatformError::new("El corrector ortográfico no está disponible."))?
            .checker;
        work(checker)
    })
}

fn open_checker() -> Result<SpellState, PlatformError> {
    let com = ComGuard::init();
    let factory = create_factory()?;
    let languages = read_languages(&factory)?;
    let language = choose_language(&languages).ok_or_else(|| {
        PlatformError::new(
            "Windows no tiene un corrector ortográfico para español instalado. Instalá el idioma español en Configuración > Hora e idioma > Idioma y región.",
        )
    })?;
    let checker =
        unsafe { factory.CreateSpellChecker(&HSTRING::from(language)) }.map_err(|err| {
            PlatformError::new(format!("No pude abrir el corrector de español: {err}"))
        })?;
    Ok(SpellState { checker, _com: com })
}

fn create_factory() -> Result<ISpellCheckerFactory, PlatformError> {
    unsafe { CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER) }.map_err(|err| {
        PlatformError::new(format!(
            "No pude iniciar el corrector ortográfico de Windows: {err}"
        ))
    })
}

fn read_languages(factory: &ISpellCheckerFactory) -> Result<Vec<String>, PlatformError> {
    let languages = unsafe { factory.SupportedLanguages() }.map_err(|err| {
        PlatformError::new(format!(
            "No pude consultar los idiomas del corrector: {err}"
        ))
    })?;
    Ok(collect_strings(&languages))
}

fn choose_language(languages: &[String]) -> Option<String> {
    for preferred in PREFERRED_LANGUAGES {
        if let Some(found) = languages
            .iter()
            .find(|language| language.eq_ignore_ascii_case(preferred))
        {
            return Some(found.clone());
        }
    }
    languages
        .iter()
        .find(|language| language.to_ascii_lowercase().starts_with("es"))
        .cloned()
}

fn has_error(errors: &IEnumSpellingError) -> bool {
    let mut error: Option<ISpellingError> = None;
    let hr = unsafe { errors.Next(&mut error) };
    hr.0 == 0 && error.is_some()
}

fn collect_strings(enumerator: &IEnumString) -> Vec<String> {
    let mut values = Vec::new();
    loop {
        let mut item = [PWSTR::null()];
        let mut fetched = 0u32;
        let hr = unsafe { enumerator.Next(&mut item, Some(&mut fetched)) };
        if hr.is_err() || fetched == 0 || item[0].0.is_null() {
            break;
        }
        let text = take_string(item[0].0);
        if !text.is_empty() {
            values.push(text);
        }
    }
    values
}

fn take_string(ptr: *mut u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe {
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
        CoTaskMemFree(Some(ptr as *const c_void));
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_spanish_language_with_priority() {
        let list = ["en-US", "es-MX", "es-CR"].map(str::to_string);
        assert_eq!(choose_language(&list).as_deref(), Some("es-CR"));
        let list = ["en-US", "es-ES", "es-419"].map(str::to_string);
        assert_eq!(choose_language(&list).as_deref(), Some("es-419"));
        let list = ["en-US", "es-PA"].map(str::to_string);
        assert_eq!(choose_language(&list).as_deref(), Some("es-PA"));
        let list = ["en-US", "fr-FR"].map(str::to_string);
        assert_eq!(choose_language(&list), None);
    }

    #[test]
    fn windows_spell_checker_works_or_explains_missing_spanish() {
        let languages = installed_languages().unwrap_or_default();
        if choose_language(&languages).is_none() {
            let error = check_word("holaa").unwrap_err();
            assert!(error.to_string().contains("español"), "{error}");
            return;
        }
        let good = check_word("hola").unwrap();
        assert!(!good.misspelled, "«hola» debería ser correcta");
        let bad = check_word("holaa").unwrap();
        assert!(bad.misspelled, "«holaa» debería marcarse como error");
        assert!(!bad.suggestions.is_empty());
    }

    struct WindowsCorrector;

    impl atajo_platform::spell::Corrector for WindowsCorrector {
        fn check(&self, word: &str) -> Result<WordCheck, PlatformError> {
            check_word(word)
        }
    }

    #[test]
    fn real_windows_api_corrects_sample_text() {
        let languages = installed_languages().unwrap_or_default();
        if choose_language(&languages).is_none() {
            return;
        }
        let input = "En la tard salí a caminar por el parqe de mi barió. El dia estaba muy bonito i el sol brillaba con mucha fuersa en el sielo asul. Mientras caminaba, bi a un pero pekeño que corría detras de una pelota roja que abía caido serca de un arvol grande. Su dueño, un señor mayor con somvrero, se reia mucho mirando como el animalito saltava de alegría sin parar. Despues me senté en una vanca de madera para descansar un rato y comerme un elado de fresa que avia conprado en la tienda de la esqina. El sabor estava delisioso y muy refrescante para el kalor que hacía. A mi lado se sentó una muchacha que estaba leyend un libro muy grueso i paresía mui consetrada en la istoria. Cuando empesó a oscureser, las luses de la calle se ensendieron poco a poco y el viento se puso un poko fresco. Decidí volver a mi kasa antes de que se isiera más noche. Al llegar, preparé una sena lijera i me puse a ver mi serie faborita en la televición asta que me dio sueño y me fui a dormir.";
        let expected = "En la tarde salí a caminar por el parque de mi barrio. El día estaba muy bonito y el sol brillaba con mucha fuerza en el cielo azul. Mientras caminaba, vi a un perro pequeño que corría detrás de una pelota roja que había caído cerca de un árbol grande. Su dueño, un señor mayor con sombrero, se reía mucho mirando como el animalito saltaba de alegría sin parar. Después me senté en una banca de madera para descansar un rato y comerme un helado de fresa que había comprado en la tienda de la esquina. El sabor estaba delicioso y muy refrescante para el calor que hacía. A mi lado se sentó una muchacha que estaba leyendo un libro muy grueso y parecía muy concentrada en la historia. Cuando empezó a oscurecer, las luces de la calle se encendieron poco a poco y el viento se puso un poco fresco. Decidí volver a mi casa antes de que se hiciera más noche. Al llegar, preparé una cena ligera y me puse a ver mi serie favorita en la televisión hasta que me dio sueño y me fui a dormir.";
        let corrected = atajo_platform::spell::correct_text(&WindowsCorrector, input).unwrap();
        assert_eq!(corrected, expected);
    }
}
