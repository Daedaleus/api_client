# Variablen, Umgebungen und Secrets

[English](../../manual/environments.md)

<!-- {% raw %} -->

## Variablen

Schreib `{{name}}` in URL, Parameter, Header, Body oder Auth-Felder; beim Senden wird
es ersetzt. Eine unbekannte Variable stoppt den Request mit einer Meldung, die sie
nennt. Halb Ausgefülltes wird nie gesendet.

Tippst du `{{`, schlägt die App die passenden Variablen vor, mit Wert und Herkunft;
Pfeiltasten und **Enter** übernehmen den Namen. Das geht in URL, Parametern, Headern,
Body und Auth.

**Was steckt in einer Variable?** Zeig mit der Maus auf das Feld, im Body auf die Variable
selbst: Ein Fenster nennt ihren Wert und woher er kommt, z. B. *Umgebung „Dev“*. Secrets
bleiben verdeckt. Kennt die App eine Variable nicht, steht das dort, und das Feld ist rot
unterstrichen.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../images/variables-dark.de.webp">
  <img src="../../images/variables-light.de.webp" alt="Die Maus steht auf der URL eines Requests; ein kleines Fenster zeigt baseUrl mit Wert und der Umgebung Staging, aus der er kommt">
</picture>

Variablen kannst du an mehreren Stellen festlegen:

| Wo | Gilt für | Bearbeiten |
|---|---|---|
| Collection | alle Requests der Collection | Klick auf die Collection → *Variablen* |
| Umgebung | alle Requests, solange die Umgebung gewählt ist | *Umgebung* in der Navigation, oder oben rechts *Umgebung bearbeiten* |
| Ordner | Requests im Ordner und seinen Unterordnern | Klick auf den Ordner → *Variablen* |
| Request | nur diesen Request | Bereich *Variablen* des Requests |
| Skripte | die folgenden Requests der Collection, bis sie geschlossen wird | `env.set(…)` in einem [Skript](../scripting.md) |

### Dynamische Werte

Sie musst du nicht festlegen, bei jedem Einsetzen entstehen sie neu. In der App findest du
sie unter *Eingebaute Werte*, überall, wo du Variablen bearbeitest; ein Klick kopiert sie.

| Du schreibst | Gesendet wird |
|---|---|
| `{{$uuid}}` | eine zufällige UUID (auch als `{{$guid}}` und `{{$randomUUID}}`) |
| `{{$now}}` | Datum und Uhrzeit von jetzt, z. B. `2026-12-30T14:05:05` |
| `{{$today}}` | das heutige Datum, z. B. `2026-12-30` |
| `{{$timestamp}}` | Sekunden seit 1970, z. B. `1798635905` (`{{$timestampMs}}`: Millisekunden) |
| `{{$isoTimestamp}}` | Datum und Uhrzeit in UTC, z. B. `2026-12-30T13:05:05.007Z` |
| `{{$randomInt}}` | eine ganze Zahl von 0 bis 1000; `{{$randomInt 1 6}}`: von 1 bis 6 |
| `{{$randomString}}` | 16 Kleinbuchstaben und Ziffern; `{{$randomString 8}}`: 8 davon |
| `{{$randomEmail}}` | eine zufällige Adresse bei `example.com` |

Steht `{{$uuid}}` zweimal in einem Request, sind es zwei verschiedene Werte. Brauchst du
denselben Wert mehrmals, setz im Skript vor dem Senden eine Variable:
`env.set('orderId', …)`. Eine eigene Variable mit demselben Namen hat Vorrang.

#### Zeit: früher, später, anderswo, in anderer Form

Nach `$now` und `$today` kannst du, durch Leerzeichen getrennt und in beliebiger Reihenfolge,
schreiben:

| Was | Beispiel | Gesendet wird |
|---|---|---|
| Versatz | `{{$now +2h}}`, `{{$now -1d +30m}}` | `2026-12-30T16:05:05`, `2026-12-29T14:35:05` |
| Zeitzone | `{{$now utc}}`, `{{$now America/New_York}}` | `2026-12-30T13:05:05`, `2026-12-30T08:05:05` |
| `iso`: mit Abstand zu UTC | `{{$now iso}}` | `2026-12-30T14:05:05+01:00` |
| Format in einfachen Anführungszeichen | `{{$now 'dd.MM.yyyy HH:mm'}}` | `30.12.2026 14:05` |
| Alles zusammen | `{{$now +1d utc 'yyyy-MM-ddTHH:mm:ssZ'}}` | `2026-12-31T13:05:05Z` |

- **Einheiten:** `s`, `m` (Minuten), `h`, `d` (Tage), `w` (Wochen), `mo` (Monate), `y` (Jahre).
  Ab Tagen bleibt die Uhrzeit gleich, auch wenn die Sommerzeit beginnt oder endet.
- **Format:** `yyyy`, `yy`, `MM`, `dd`, `HH`, `mm`, `ss`, `SSS` (Millisekunden) und `XXX`
  (Abstand zu UTC). Alles andere bleibt, wie du es schreibst.
- **Zeitzone:** Ohne Angabe gilt die des Rechners. Auf einem Build-Server ist das meist UTC,
  nenn die Zone also, wenn es darauf ankommt.
- **`$today`** beginnt um Mitternacht: `{{$today +8h 'yyyy-MM-ddTHH:mm:ss'}}` ist heute 8 Uhr.
- `$timestamp`, `$timestampMs` und `$isoTimestamp` lassen sich auch verschieben:
  `{{$timestamp -1h}}`.
- In einer URL bedeutet `+` für viele Server ein Leerzeichen. Nimm dort `utc` statt `iso`.

In [Skripten](../scripting.md) heißt dasselbe `cdog.now('+2h utc')`, `cdog.uuid()` usw.

### Welcher Wert gilt

Der speziellere Ort gewinnt: **Collection < Umgebung < Unter-Umgebung < äußerer Ordner < innerer Ordner
< Request < Skripte**. Eine Variable des Requests gilt also vor der Umgebung, und ein
Wert, den ein Skript setzt (z. B. ein frisches Token), vor allem anderen. Von Skripten
gesetzte Variablen bleiben nur im Arbeitsspeicher und werden nie gespeichert.

## Umgebungen

Eine Umgebung ist ein Satz Variablen, zwischen denen du wechselst: *Dev*, *Staging*,
*Produktion*. Jede ist eine Datei in `environments/`.

Die Auswahl sitzt oben rechts (bei Requests einer Collection), **Strg+E** springt
dorthin. Mit *Keine Umgebung* sendest du ohne. Die App merkt sich die Wahl pro
Collection.

Gib einer Umgebung unter *Umgebung bearbeiten* eine **Farbe**, z. B. Rot für die
Produktion und Grün für die Entwicklung. Sie markiert die Auswahl oben rechts und die
Spalte in der Tabelle. Die Farbe steht in der Datei der Umgebung, dein ganzes Team sieht
also dieselbe.

### Stages und Rollen: Unter-Umgebungen

Eine Umgebung kann zu einer anderen gehören, z. B. *DEV* mit *Teilnehmer* und
*Kunde*. Die innere übernimmt alle Variablen, Secrets und die Farbe der äußeren und
ergänzt oder überschreibt sie. Die Server-Adresse steht also nur einmal in *DEV*, und
jede Rolle hat nur ihre Zugangsdaten:

| | `baseUrl` | `user` |
|---|---|---|
| DEV | `https://dev.example.com` | |
| DEV / Teilnehmer | *geerbt* | `paula` |
| DEV / Kunde | *geerbt* | `carl` |

Leg sie mit dem **+** in der Spalte der äußeren Umgebung an, oder wähle **Gehört zu**
unter *Umgebung bearbeiten*. Die Auswahl zeigt den vollen Namen. Eine Umgebung mit
Unter-Umgebungen lässt sich erst löschen, wenn diese gelöscht oder umgehängt sind. Auf
der Kommandozeile heißt es `--env DEV/Kunde`.

### Alle Umgebungen nebeneinander

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../images/environments-dark.de.webp">
  <img src="../../images/environments-light.de.webp" alt="Die Variablen einer Collection als Zeilen; Spalten für die Collection, Production, Staging und deren Unter-Umgebung Customer">
</picture>

*Umgebung* in der Navigation zeigt jede Variable der Collection als Zeile, mit einer
Spalte für die Collection und einer pro Umgebung.

- Ein leeres Feld **erbt** den Wert der Collection oder der äußeren Umgebung. Tipp etwas ein, um einen Wert zu
  setzen, und leere das Feld, um wieder zu erben. **Strg+S** oder *Speichern* schreibt
  alle Änderungen.
- **Fehlt** markiert Werte, die Requests brauchen und die weder Umgebung noch
  Collection haben. Die Liste über der Tabelle führt zu diesen Requests. Variablen, die
  ein Skript oder Flow mit festem Namen setzt (`env.set('token', …)`), werden nicht
  gemeldet.
- Das Schloss neben einem Wert macht daraus ein Secret. Ein gespeichertes Secret
  erscheint als Punkte; Tippen ersetzt es.
- Die Seite zeigt auch, wer die Secrets lesen kann, und erklärt für die angeklickte
  Variable, welcher Wert gilt, für den gerade offenen Request, falls es einen gibt.

Der Stift in einer Spalte öffnet nur diese Umgebung: Hier benennst du sie um, löschst
sie, gibst ihr eine Farbe oder schaltest Variablen aus.

## Secrets

Tokens, Passwörter und API-Keys gehören in **Secrets**: Setz in der Zeile der Variable
den Haken *Secret*. Das geht in Umgebungen genauso wie in der Collection, einem Ordner
oder einem Request. Nimm die Umgebung für Werte, die sich je Server unterscheiden, und
die Collection für solche, die überall gleich sind.

Neu bei dem Thema? [Secrets einfach erklärt](secrets.md) beginnt ganz vorne.

- Der Wert wird **verschlüsselt** im Ordner `secrets` gespeichert, nie im Klartext:
  `<umgebung>.age` für eine Umgebung, `.collection.age` für die Collection mit ihren
  Ordnern und Requests. Die anderen Dateien sagen nur, dass die Variable ein Secret ist.
- Die App zeigt den Wert nie an, das Feld bleibt leer. Ein neuer Wert ersetzt den alten,
  ein leeres Feld behält ihn.
- In der URL-Vorschau und im [Verlauf](history.md) sind Secrets verdeckt.

Verschlüsselt wird mit [age](https://age-encryption.org/). Dein eigener Schlüssel
entsteht bei der ersten Verwendung im Konfigurationsordner der App, nie in der
Collection.

### Secrets mit Team und CI teilen

Secrets werden für alle **Empfänger** verschlüsselt, die in `.age-recipients` im Ordner
der Collection stehen. Die verschlüsselten Dateien dürfen also ins Git, und jeder
Empfänger kann sie entschlüsseln.

1. Ein Teammitglied kopiert den eigenen öffentlichen Schlüssel: Schlüssel-Knopf oben
   rechts (*Empfänger der Secrets*) → *Dein öffentlicher Schlüssel* → *Kopieren*.
2. Du trägst ihn unter *Empfänger* ein (ein Schlüssel `age1…` oder ein SSH-Schlüssel
   `ssh-ed25519 …` / `ssh-rsa …`) und speicherst. Alle Secrets werden für die neue Liste
   neu verschlüsselt.
3. Committe `.age-recipients` und `secrets/`. Nach dem Pull kann das Teammitglied die
   Secrets benutzen.

Entferne deinen eigenen Schlüssel nicht aus der Liste (der Dialog warnt dich), sonst
kannst du die Secrets selbst nicht mehr entschlüsseln.

Für die CI erzeugst du einen Schlüssel für die Pipeline, trägst den öffentlichen als
Empfänger ein und gibst der Pipeline den privaten in der Umgebungsvariable
`CDOG_IDENTITY` ([Kommandozeile](../cli.md)). Unverschlüsselte SSH-Schlüssel in
`~/.ssh` (`id_ed25519`, `id_rsa`) werden ebenfalls benutzt; andere age- und
SSH-Schlüssel [fügst du selbst hinzu](secrets.md#vorhandene-schlüssel-benutzen).

Lässt sich ein Secret nicht entschlüsseln (kein passender Schlüssel), funktionieren
normale Variablen weiter. Ein Request, der das Secret braucht, stoppt mit einer Meldung,
die den Grund nennt.

<!-- {% endraw %} -->
