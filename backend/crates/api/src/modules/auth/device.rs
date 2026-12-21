//! Resumen legible del dispositivo de una sesión a partir del `User-Agent`.
//!
//! Solo se guarda este resumen ("Chrome en Windows"), nunca la cabecera completa
//! ni la IP: basta para reconocer una sesión y es el mínimo de datos personales.
//! Es una aproximación (el `User-Agent` lo controla el cliente), no una prueba.

/// Navegador y sistema, p. ej. "Firefox en Linux". Sin cabecera: "Dispositivo desconocido".
pub fn describe(user_agent: Option<&str>) -> String {
    let Some(ua) = user_agent.map(str::trim).filter(|ua| !ua.is_empty()) else {
        return "Dispositivo desconocido".into();
    };
    match (browser(ua), os(ua)) {
        (Some(b), Some(o)) => format!("{b} en {o}"),
        (Some(b), None) => b.into(),
        (None, Some(o)) => format!("Navegador en {o}"),
        (None, None) => "Dispositivo desconocido".into(),
    }
}

fn browser(ua: &str) -> Option<&'static str> {
    // El orden importa: Edge y Opera también dicen "Chrome"; Chrome también dice "Safari".
    if ua.contains("Edg/") || ua.contains("EdgA/") || ua.contains("EdgiOS/") {
        Some("Edge")
    } else if ua.contains("OPR/") || ua.contains("Opera") {
        Some("Opera")
    } else if ua.contains("SamsungBrowser/") {
        Some("Samsung Internet")
    } else if ua.contains("Firefox/") || ua.contains("FxiOS/") {
        Some("Firefox")
    } else if ua.contains("Chrome/") || ua.contains("CriOS/") {
        Some("Chrome")
    } else if ua.contains("Safari/") && ua.contains("Version/") {
        Some("Safari")
    } else {
        None
    }
}

fn os(ua: &str) -> Option<&'static str> {
    if ua.contains("iPhone") {
        Some("iPhone")
    } else if ua.contains("iPad") {
        Some("iPad")
    } else if ua.contains("Android") {
        Some("Android")
    } else if ua.contains("Windows") {
        Some("Windows")
    } else if ua.contains("CrOS") {
        Some("ChromeOS")
    } else if ua.contains("Mac OS X") || ua.contains("Macintosh") {
        Some("Mac")
    } else if ua.contains("Linux") {
        Some("Linux")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::describe;

    #[test]
    fn recognises_common_browsers_and_systems() {
        let cases = [
            (
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
                "Chrome en Windows",
            ),
            (
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0",
                "Edge en Windows",
            ),
            (
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Safari/605.1.15",
                "Safari en Mac",
            ),
            (
                "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1",
                "Safari en iPhone",
            ),
            (
                "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36",
                "Chrome en Android",
            ),
            (
                "Mozilla/5.0 (X11; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0",
                "Firefox en Linux",
            ),
        ];
        for (ua, expected) in cases {
            assert_eq!(describe(Some(ua)), expected, "{ua}");
        }
    }

    #[test]
    fn unknown_or_missing_agents_have_a_neutral_label() {
        assert_eq!(describe(None), "Dispositivo desconocido");
        assert_eq!(describe(Some("  ")), "Dispositivo desconocido");
        assert_eq!(describe(Some("curl/8.5.0")), "Dispositivo desconocido");
        assert_eq!(describe(Some("Something (Windows NT 10.0)")), "Navegador en Windows");
    }
}
