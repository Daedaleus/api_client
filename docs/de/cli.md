# Kommandozeile

[English](../cli.md)

`clidog` führt die Requests einer Collection nacheinander aus (alle, einen Ordner oder
einen einzelnen Request), mit einer Umgebung, und berichtet, was passiert ist. Gedacht ist es für
CI-Pipelines und Skripte.

## Download

**Mit der App:** Die Installer für Windows und das `.deb` bringen `clidog` mit. Öffne danach ein
neues Terminal, dann ist es da. Unter macOS verlinkst du es einmal:

```sh
sudo mkdir -p /usr/local/bin
sudo ln -s /Applications/CDog.app/Contents/MacOS/clidog /usr/local/bin/clidog
```

**Ohne die App,** zum Beispiel für die CI oder neben dem AppImage, gibt es die Kommandozeile als
eigenen Download: ein Programm ohne Installer. Die Adressen führen immer zur neuesten Version:

| System | Datei |
|---|---|
| Windows | [clidog-windows-x64.zip](https://github.com/Daedaleus/api_client/releases/latest/download/clidog-windows-x64.zip) |
| Linux (ab glibc 2.35) | [clidog-linux-x64.tar.gz](https://github.com/Daedaleus/api_client/releases/latest/download/clidog-linux-x64.tar.gz) |
| macOS | [clidog-macos-universal.tar.gz](https://github.com/Daedaleus/api_client/releases/latest/download/clidog-macos-universal.tar.gz) |

In einer Pipeline unter Linux:

```sh
curl -fsSL https://github.com/Daedaleus/api_client/releases/latest/download/clidog-linux-x64.tar.gz | tar -xz
./clidog-linux-x64/clidog run ./my-api --env Staging
```

Soll jeder Lauf dieselbe Version nehmen, ersetze `latest/download` durch `download/v0.8.0`.
macOS blockiert ein mit dem Browser geladenes Programm; mit `curl` wie oben geladen startet
es. Aus dem Quellcode baust du es mit `cargo build --release -p cdog_cli`.

## Requests ausführen

```sh
clidog run ./my-api --env Staging
clidog run ./my-api --env Staging --only Auth/Login
clidog run ./my-api --env Staging --format junit > report.xml
clidog run ./my-api --env Staging --data users.csv --delay 200 --bail
```

| Option | Bedeutung |
|---|---|
| `--env <name>` | Die Umgebung nach ihrem Namen. Gehört sie zu einer anderen, ist das der volle Name `DEV/Kunde`; der kurze reicht, wenn nur eine so heißt. |
| `--only <pfad>` | Nur der Ordner oder Request an diesem Pfad aus Namen, z. B. `Auth` oder `Auth/Login`. |
| `--format text\|json\|junit` | Text für Menschen (Standard), JSON für Programme, JUnit-XML für CI-Systeme. Alles geht auf die Standardausgabe. |
| `--allow-error-status` | Ein Status ab 400 zählt nicht als Fehlschlag. |
| `--check-schema` | Antworten, die von der OpenAPI-Beschreibung abweichen, aus der die Collection stammt, zählen als Fehlschlag ([was geprüft wird](manual/import-export.md#antworten-prüfen)). |
| `--data <datei>` | Eine Datendatei (`.csv` oder `.json`): ein Durchlauf pro Zeile, die Spalten als Variablen. |
| `--iterations <n>`, `-n` | Wie oft die Requests laufen; Standard ist einmal pro Datenzeile (mindestens einmal). Bei mehr Durchläufen als Zeilen gilt die letzte Zeile weiter. |
| `--delay <ms>` | Pause zwischen zwei Requests, in Millisekunden. |
| `--bail` | Nach dem ersten fehlgeschlagenen Request anhalten. |

Requests laufen in der Reihenfolge des Baums, jeder genau so, wie ihn die App senden würde: mit
Variablen aller Ebenen, geerbter Auth und Zertifikatsprüfung. Lässt sich ein Request nicht senden
(unbekannte Variable, fehlende Datei), gilt er als fehlgeschlagen, und der Lauf geht weiter.

**Datendateien** geben jedem Durchlauf eigene Variablen, wie in Postman und Bruno:

- CSV: Die erste Zeile nennt die Variablen, jede weitere ist ein Durchlauf. Felder in doppelten
  Anführungszeichen dürfen Kommas, Zeilenumbrüche und verdoppelte Anführungszeichen (`""`)
  enthalten.
- JSON: eine Liste von Objekten, z. B. `[{"user": "alice"}, {"user": "bob"}]`. Zahlen und andere
  Werte werden als ihr JSON-Text benutzt.

Eine Datenvariable gilt vor gleichnamigen der Collection, der Umgebung, der Ordner und des
Requests; Variablen aus Skripten gelten noch vor ihr. Bei mehreren Durchläufen zeigt der
Textbericht eine Überschrift pro Durchlauf, JUnit-Namen enden auf `[2]`, `[3]` …, und JSON hat pro
Ergebnis eine `iteration`.

**Exit-Code:** `0`, wenn alle Requests bestanden haben, `1`, wenn einer fehlgeschlagen ist (keine
Antwort oder ein Status ab 400), `2`, wenn der Lauf nicht starten konnte (dort ist keine Collection,
unbekannte Umgebung, nichts passt zu `--only`).

**Secrets** werden mit dem eigenen Schlüssel entschlüsselt (demselben wie in der App). In der CI
legst du den Inhalt einer age-Schlüsseldatei in die Umgebungsvariable `CDOG_IDENTITY` und
trägst ihren öffentlichen Schlüssel als Empfänger der Collection ein
([Secrets einfach erklärt](manual/secrets.md#secrets-in-der-ci)). Vor 0.6 hieß die Variable
`API_CLIENT_IDENTITY` und das Programm `api-client-cli`. Der alte Name der Variable funktioniert
weiterhin.

**OAuth 2:** Client Credentials funktionieren wie in der App. Der Authorization Code öffnet den
Browser zur Anmeldung, ist also für Läufe auf dem eigenen Rechner gedacht, nicht für die CI.

**Sprache:** Texte richten sich nach `LC_ALL`, `LC_MESSAGES` oder `LANG` (Deutsch oder Englisch).
JSON und JUnit sind in jeder Sprache gleich, abgesehen von Fehlermeldungen.

**Skripte und Tests** laufen wie in der App ([Skripte und Tests](scripting.md)): Variablen, die ein
Skript setzt, gelten für die folgenden Requests des Laufs. Ein Request besteht nur, wenn er eine
Antwort bekam (unter 400, außer mit `--allow-error-status`), sein Skript nach der Response nicht
scheiterte und alle seine Tests bestanden. Der Textbericht nennt jeden Test unter seinem Request,
JSON hat sie pro Ergebnis, und JUnit hat einen Testfall pro Request und einen pro Test.

## Flows

`clidog flows` führt die [Flows](scripting.md#flows) einer Collection aus, ihre Tests über
mehrere Requests:

```sh
clidog flows ./my-api --env Staging
clidog flows ./my-api --env Staging --only order --format junit > report.xml
```

| Option | Bedeutung |
|---|---|
| `--env <name>` | Die Umgebung nach ihrem Namen. Gehört sie zu einer anderen, ist das der volle Name `DEV/Kunde`; der kurze reicht, wenn nur eine so heißt. |
| `--only <name>` | Nur dieser Flow, z. B. `order` für `flows/order.flow.ts`. |
| `--retries <n>` | Einen gescheiterten Test bis zu `n`-mal wiederholen (0 bis 10). Eigene `retries` eines Tests gelten vor. |
| `--format text\|json\|junit` | Wie oben. JUnit hat eine Suite pro Flow und einen Testfall pro Test. |

Der Textbericht zeigt nur bei gescheiterten Tests, was passiert ist: Schritte, Requests, Prüfungen
und Log, der Reihe nach. Der JSON-Bericht enthält es immer (`timeline`). Exit-Code: `0`, wenn alle
Tests bestanden haben, `1`, wenn ein Test scheiterte oder ein Flow abbrach, `2`, wenn die Flows
nicht starten konnten (keine Collection, unbekannte Umgebung, kein Flow vorhanden).

## Zugriffe von Rollen

`clidog access` prüft, ob jede Rolle noch die Status bekommt, die beim
[Vergleichen der Rollen](manual/collections.md#rollen-vergleichen) in der App festgehalten wurden:

```sh
clidog access ./my-api
clidog access ./my-api --env DEV/Gast --only Orders --format junit > report.xml
```

| Option | Bedeutung |
|---|---|
| `--env <name>` | Nur diese Umgebung; mehrfach möglich. Ohne Angabe alle mit festgehaltenem Status. |
| `--only <pfad>` | Nur dieser Ordner oder Request nach seinen Namen, z. B. `Orders/List`. |
| `--delay <ms>` | Pause zwischen zwei Requests. |
| `--format text\|json\|junit` | Wie oben. JUnit hat einen Testfall pro Rolle und Request. |

Gesendet werden nur Requests mit festgehaltenem Status, egal mit welcher Methode, nach der in der
App gewählten Anmeldung. Exit-Code: `0`, wenn jeder Status stimmt, `1`, wenn einer abweicht, eine
Anmeldung scheiterte oder ein Server nicht antwortete, `2`, wenn die Prüfung nicht starten konnte
(keine Collection, unbekannte Umgebung, nichts festgehalten).
