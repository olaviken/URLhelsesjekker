# URL helsesjekker

[![CI](https://github.com/olaviken/URLhelsesjekker/actions/workflows/ci.yml/badge.svg)](https://github.com/olaviken/URLhelsesjekker/actions/workflows/ci.yml)

Kommandolinjeverktøy i Rust som sjekker om nettsider og HTTP-endepunkter svarer som forventet. Alle mål sjekkes samtidig, og resultatet skrives som JSON.

Utviklet i samarbeid med Claude (Anthropic) som en måte å lære Rust på.

## Funksjoner

- Samtidige sjekker med justerbar grense
- Forventet statuskode per mål
- Måler svartid og markerer trege svar
- Følger omdirigeringer og sjekker adressen de ender på
- Registrerer IP-adressen til serveren som svarte
- Sjekker når TLS-sertifikatet utløper og varsler i god tid
- Overvåkingsmodus som sjekker på nytt med fast mellomrom
- Avslutningskoder som passer i skript

## Kom i gang

Krever Rust 1.88 eller nyere ([rustup](https://rustup.rs)).

```sh
git clone https://github.com/olaviken/URLhelsesjekker.git
cd URLhelsesjekker
cargo build --release
cargo run --release -- targets.toml
```

Programmet ligger i `target/release/` og kan kjøres direkte:

```sh
# Linux og macOS
./target/release/helsesjekker targets.toml > resultat.json

# Windows (PowerShell)
.\target\release\helsesjekker.exe targets.toml > resultat.json
```

JSON skrives til stdout, og en kort oppsummering til stderr.

### Overvåkingsmodus

Med `--interval` kjører programmet runde etter runde til du trykker Ctrl+C. Hver runde skrives som én JSON-linje til stdout:

```sh
./target/release/helsesjekker --interval 60 targets.toml
```

`--help` viser alle valg, og `--version` viser versjonen.

## Konfigurasjon

```toml
timeout_ms = 5000      # maks tid per mål, inkludert omdirigeringer (standard 5000)
slow_after_ms = 800    # svartid over dette gir "degraded" (standard 1000)
concurrency = 8        # maks samtidige sjekker (standard 8)
# user_agent = "helsesjekker/0.1 (contact: deg@example.com)"
# max_redirects = 5    # 0 slår av omdirigering (standard 5)
# cert_warn_days = 14  # "degraded" hvis sertifikatet utløper snart, 0 slår av (standard 14)

[[targets]]
url = "https://example.com"
expected = 200
```

`expected` må være mellom 100 og 599. Omdirigeringer følges når statuskoden ikke er den du forventer. Sett `expected = 301` hvis du vil sjekke at selve omdirigeringen er på plass.

## Statuser

| Status | Betydning |
|---|---|
| `healthy` | Riktig statuskode, innen svartidsgrensen |
| `degraded` | Riktig statuskode, men for tregt (regnes som oppe) |
| `unhealthy` | Svar med feil statuskode |
| `unreachable` | Ingen svar: tidsavbrudd, DNS-feil eller avvist tilkobling |

## Utdata

```json
[
  {
    "url": "https://example.com",
    "status": "healthy",
    "code": 200,
    "latency_ms": 143,
    "checked_at_unix_ms": 1765900000000,
    "ip": "93.184.216.34",
    "cert": { "expires": "2027-03-01", "days_remaining": 70 }
  }
]
```

Omdirigeringer vises under `redirects` når de ble fulgt. `cert` vises for https-mål og viser når sertifikatet utløper. Er det færre dager igjen enn `cert_warn_days`, blir et ellers friskt svar `degraded`.

## Avslutningskoder

| Kode | Betydning |
|---|---|
| `0` | Alle mål er oppe |
| `1` | Minst ett mål er `unhealthy` eller `unreachable` |
| `2` | Feil i bruk eller konfigurasjon |

## Utvikling

```sh
cargo test
```

Testene bruker en lokal mock-server og trenger ikke internett. `tests/cli_integration.rs` kjører selve programmet og sjekker JSON og avslutningskoder.

## Lisens

MIT. Se [LICENSE](LICENSE).
