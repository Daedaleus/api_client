# Erste Schritte

[English](../../manual/getting-started.md)

<!-- {% raw %} -->

## Das Fenster

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../images/request-dark.de.webp">
  <img src="../../images/request-light.de.webp" alt="Das Fenster mit den Collections links, einem POST-Request mit JSON-Body und darunter der Antwort mit Status 201">
</picture>

- **Kopfzeile:** Hier wählst du ein [Projekt](collections.md#projekte-collections-die-zusammengehören),
  um nur dessen Collections zu sehen, suchst Requests (**Strg+K**) und wechselst
  die [Umgebung](environments.md).
- **Navigation (ganz links):** *Requests*,
  [*Flows*](collections.md#flows-tests-über-mehrere-requests),
  [*Läufe*](collections.md#eine-collection-oder-einen-ordner-ausführen),
  [*Umgebung*](environments.md#alle-umgebungen-nebeneinander), der
  [*Verlauf*](history.md) und die [*Einstellungen*](settings.md). Flows, Läufe und
  Umgebungen gehören zu einer Collection; sind mehrere offen, wählst du sie oben
  im jeweiligen Bereich.
- **Seitenleiste:** deine offenen Collections als Baum. Der Ordner-Knopf öffnet
  eine Collection, das Menü *Neu* legt Requests und Collections an und importiert
  aus anderen Programmen.
- **Tabs (oben):** Jeder offene Request hat einen Tab. Ein Punkt heißt: Es gibt
  ungespeicherte Änderungen.
- **Editor:** Methode und URL, darunter die Bereiche *Params*, *Headers*, *Body*,
  *Auth*, *Variablen*, *Einstellungen*, *Skripte* und *Docs*, bei gespeicherten
  Requests auch *Beispiele*.
- **Antwort (unter dem Editor):** Status, Zeit, Größe sowie Body, Headers, Log
  der Skripte und Testergebnisse.

## Ein erster Request

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../images/start-dark.de.webp">
  <img src="../../images/start-light.de.webp" alt="Die Startseite mit dem Feld für die URL, den zuletzt geöffneten Collections und den Formaten zum Importieren">
</picture>

Um eine API auszuprobieren, brauchst du keine Collection. Solange kein Request
offen ist, fragt die Startseite, was du senden willst:

1. Füge eine URL ein, z. B. `https://petstore3.swagger.io/api/v3/pet/1`, und
   drücke **Enter**. Sie öffnet sich als nicht gespeicherter Tab. Ohne `http://`
   oder `https://` wird `http://` angenommen.
2. Wähle die Methode und drücke **Senden** oder **Strg+Enter**.

Die Startseite versteht auch eine Methode vor der URL (`POST https://…`), einen
cURL-Befehl (**Umschalt+Enter** für eine neue Zeile) und einen Link zu einer
API-Beschreibung, die sie dann [importiert](import-export.md). Erkennt sie einen
Link falsch, steht die andere Möglichkeit unter dem Eingabefeld. Darunter findest
du die zuletzt geöffneten Collections und die Formate, die du importieren kannst.
Einen leeren Request öffnest du mit **Strg+N**. Die Seite erscheint wieder, wenn
du alle Tabs schließt.

Solche Requests werden nicht gespeichert. Um einen Request zu behalten, lege ihn in
einer Collection an (nächster Abschnitt) oder öffne eine
[importierte](import-export.md) Collection.

## Deine erste Collection

Eine Collection ist ein Ordner auf deiner Festplatte.

1. *Neu* → *Neue Collection …*, dann einen leeren Ordner und einen Namen wählen.
2. In der Seitenleiste fügst du mit **+** neben der Collection (oder über ihr
   Menü ⋯) einen Request oder einen Ordner hinzu.
3. Bearbeite den Request und drücke **Speichern** oder **Strg+S**.

Jeder Request ist eine TOML-Datei in diesem Ordner. Leg den Ordner ins Git, und
dein Team bekommt jeden Request mit einem normalen Pull. Mehr dazu unter
[Collections](collections.md).

Eine vorhandene Collection öffnest du mit dem Ordner-Knopf in der Seitenleiste.
Offene Collections und Tabs sind beim nächsten Start wieder da, auch
ungespeicherte Änderungen. Passwörter, Tokens und Schlüssel, die du direkt in
einen Tab tippst, werden so nicht gemerkt (`{{variablen}}` schon). Leg sie als
[Secret](environments.md#secrets) an.

## Die Antwort lesen

- **Status:** Die Farbe zeigt die Klasse (2xx grün, 4xx/5xx rot), daneben stehen
  Zeit und Größe.
- **Body:** JSON und XML werden formatiert angezeigt; JSON, XML, HTML, JavaScript und CSS
  sind farbig. Teile lassen sich einklappen, **Strg+F** sucht darin. Sehr große
  Bodys werden gekürzt angezeigt, binäre gar nicht.
- **JSON filtern:** Ein JSONPath wie `$.items[*].id`, `$..name` oder `$.items[-1]`
  zeigt nur den gewählten Teil (Felder, `[0]`, `[*]`, `..`, Bereiche wie `[1:3]`,
  Listen wie `[0,2]`). Filter wählen Elemente nach ihrem Inhalt:
  `$.items[?(@.price > 10 && @.stock)]`, mit `== != < <= > >=`, `&&`, `||`, `!` und
  den Funktionen `length`, `count`, `match`, `search` und `value`
  ([RFC 9535](https://www.rfc-editor.org/rfc/rfc9535)). Ein Pfad allein
  (`@.stock`) fragt, ob es das Feld gibt, nicht, ob es wahr ist. *Body kopieren*
  oder *Ergebnis kopieren* legt den Body oder die Auswahl in die Zwischenablage.
- **Einen Wert verwenden:** Klick in einem JSON- oder XML-Body auf einen Wert. *Als Test
  prüfen* und *Als Variable* schreiben die passende Zeile in das
  [Skript](../scripting.md) nach der Response; sie läuft ab dem nächsten Senden.
  *Pfad kopieren* kopiert den JSONPath, bei XML den Pfad für
  [Skripte](../scripting.md#xml-und-soap). Das geht nicht, solange ein Filter aktiv
  ist.
- **Speichern …** schreibt den Body genau so, wie er ankam, in eine Datei deiner
  Wahl, auch binäre Daten und Bodys, die zum Anzeigen zu groß sind. Dafür behält
  die App die Bodys der letzten 20 Requests im Arbeitsspeicher; Antworten aus dem
  Verlauf lassen sich nicht speichern.
- **Headers**, wie sie ankamen.
- **Log** und **Tests** erscheinen, wenn [Skripte](../scripting.md) etwas
  protokolliert oder Tests ausgeführt haben. Der Tab zeigt, wie viele Tests
  bestanden sind.
- **Schema** erscheint bei Requests aus einer OpenAPI-Beschreibung und sagt, ob die
  Antwort [zu ihr passt](import-export.md#antworten-prüfen).
- **Vergleichen** zeigt, was sich [gegenüber einer früheren
  Antwort](requests.md#antworten-vergleichen) geändert hat, und *Als Beispiel
  speichern* [hebt eine Antwort auf](requests.md#beispiele).
- **Request fehlgeschlagen** heißt, dass es keine Antwort gab, z. B. weil der
  Server nicht erreichbar war. Die Meldung nennt den Grund.

Enthält eine URL `{{variablen}}`, zeigt die Zeile darunter, wohin wirklich gesendet
wird. Unbekannte Variablen stehen dabei. Zeigst du mit der Maus auf ein Feld, siehst du
[jede Variable darin mit Wert und Herkunft](environments.md#variablen).

<!-- {% endraw %} -->
