# Collections

[English](../../manual/collections.md)

## Eine Collection ist ein Ordner

```
my-api/
├── collection.toml        Name, Reihenfolge, Variablen und Auth der Collection
├── .age-recipients        für wen Secrets verschlüsselt werden (siehe Secrets)
├── environments/
│   ├── dev.toml
│   └── staging.toml
├── secrets/
│   └── dev.age            verschlüsselte Secrets von „dev“
├── auth/
│   ├── folder.toml        Name, Reihenfolge, Variablen und Auth des Ordners
│   └── login.toml
└── health.toml
```

Jeder Request ist eine kleine, lesbare TOML-Datei, Ordner sind Verzeichnisse. Das
Format ist [dokumentiert](../../format/v1.md) (Englisch). Du kannst die Dateien von
Hand oder mit anderen Programmen bearbeiten: Die App liest sie immer neu und behält
beim Speichern Kommentare und unbekannte Einträge.

Kann die App eine Datei nicht lesen, steht sie unter der Collection (*Nicht
geladen*). Der Rest der Collection funktioniert trotzdem, und die Datei wird nie
überschrieben. Die Meldung verschwindet, sobald die Datei repariert ist: Die App
liest ihre Collections neu, wenn ihr Fenster wieder den Fokus bekommt, oder mit
*Neu laden* im Menü der Collection. Offene Requests ziehen mit, außer sie haben
ungespeicherte Änderungen. Dateien aus einer neueren Version des Formats sind nur
lesbar.

## Projekte: Collections, die zusammengehören

Ein Projekt fasst Collections zusammen, z. B. alle APIs eines Produkts. Wähle es oben
links: Die App öffnet seine Collections und zeigt nur diese. *Kein Projekt (alle
Collections)* zeigt alles, was offen ist.

- **Neues Projekt …** fragt nach einem Ordner und legt dort eine `project.toml` an.
  Offene Collections in diesem Ordner gehören gleich dazu.
- **Collection hinzufügen** im Projektmenü oder *Zu Projekt hinzufügen* im Menü
  einer Collection nimmt weitere auf. *Aus … entfernen* nimmt eine heraus; ihre
  Dateien bleiben.
- Was du anlegst oder speicherst, solange ein Projekt gewählt ist, kommt automatisch
  dazu. Öffnest du eine andere Collection, fragt die App vorher, weil die Datei
  geteilt wird.
- Nicht gespeicherte Importe siehst du in jedem Projekt, bis du sie speicherst.

Committe die `project.toml` ([Format](../../format/project-v1.md), Englisch), und
dein Team kann sie benutzen: Mit **Projekt öffnen …** wählt man ihren Ordner. Die App
liest die Datei neu, wenn ihr Fenster den Fokus bekommt, und öffnet neu
hinzugekommene Collections. Die Pfade sind relativ zur Datei, die Collections müssen
also auf jedem Rechner am selben Platz liegen. Am einfachsten legst du alles in
dasselbe Repository. Fehlt eine Collection, sagt die App, welche.

Umgebungen und Variablen gehören weiterhin zur einzelnen Collection.

## Sortieren und verwalten

Über das Menü ⋯ einer Collection, eines Ordners oder Requests (oder per
Rechtsklick):

- **Neuer Request**, **Neuer Ordner** – in der Collection oder im Ordner.
- **Umbenennen** – ändert den angezeigten Namen; Datei oder Ordner auf der Festplatte
  behalten ihren. Eine umbenannte Collection heißt bei allen so, die sie teilen.
- **Duplizieren** – kopiert einen Request oder einen Ordner mit Inhalt direkt hinter
  das Original; die Kopie bekommt neue IDs.
- **Verschieben** – *Nach oben* und *Nach unten* im Ordner, *In Ordner …* in einen
  anderen Ordner oder auf die oberste Ebene. Mit der Maus ziehst du Requests und
  Ordner: Die Linie über oder unter einer Zeile zeigt, wo sie landen, ein umrandeter
  Ordner heißt „hinein“.
- **Löschen** – legt die Datei oder den Ordner in den Papierkorb des Systems, nie
  endgültig.

Der Pfeil vor einer Collection oder einem Ordner klappt sie auf und zu. Die App merkt
sich, welche Collections zugeklappt sind; der Filter durchsucht auch diese.

Die Reihenfolge steht unter `order` in `collection.toml` und `folder.toml`. Was dort
fehlt (z. B. von Hand oder durch einen Merge dazugekommen), folgt danach, nach Namen
sortiert.

## Requests finden

- **Strg+K** durchsucht alle offenen Collections: Tipp Wörter aus Name, URL, Methode,
  Ordner oder Collection; Pfeiltasten und **Enter** öffnen den Request.
- Das Feld **Filter** über dem Baum zeigt nur noch passende Requests und Ordner.

## Eine Collection oder einen Ordner ausführen

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../images/runs-dark.de.webp">
  <img src="../../images/runs-light.de.webp" alt="Ein fertiger Lauf: sechs Requests mit Status und Zeit und die Tests des letzten">
</picture>

*Läufe* in der Navigation oder *Ausführen …* im Menü einer Collection oder eines
Ordners sendet alle Requests nacheinander in der Reihenfolge des Baums, mit der oben
rechts gewählten Umgebung. Die Ergebnisse füllen eine Tabelle: eine Zeile pro Request,
eine Spalte pro Durchlauf.

- **Datendatei** (CSV oder JSON): ein Durchlauf pro Zeile. Die Spalten werden
  Variablen und gelten vor denen von Umgebung, Collection, Ordnern und Request.
- **Durchläufe** und **Pause** zwischen den Requests (Millisekunden).
- **Beim ersten Fehler anhalten** und **Status ab 400 zählt als bestanden**, falls ein
  Fehlerstatus die erwartete Antwort ist.

**Anhalten** bricht nach dem laufenden Request ab. Ein Klick auf ein Ergebnis zeigt
seine Tests; **Antwort öffnen** zeigt es als Tab, und **Nur diesen wiederholen** sendet
den Request noch einmal mit den Daten seines Durchlaufs. Dieselben Läufe gibt es in der
CI mit der [Kommandozeile](../cli.md).

## Rollen vergleichen

Wer darf was? *Rollen vergleichen …* im Menü einer Collection oder eines Ordners oder
der Schalter oben unter *Läufe* sendet dieselben Requests mit mehreren
[Umgebungen](environments.md#stages-und-rollen-unter-umgebungen), z. B. *DEV / User*
und *DEV / Gast*. Die Tabelle hat eine Zeile pro Request und eine Spalte pro Rolle, mit
Status und Größe jeder Antwort. Requests, bei denen die Rollen unterschiedliche Status
bekamen, sind markiert.

- **Zuerst senden**: ein Request oder Ordner, mit dem jede Rolle beginnt, meist ihre
  Anmeldung. Cookies und Variablen aus Skripten bleiben innerhalb einer Rolle und werden
  danach vergessen, niemand arbeitet also mit der Sitzung einer anderen Rolle.
- **Nur lesende Requests** ist anfangs an und lässt alles außer GET, HEAD und OPTIONS
  weg. Schalte es aus, um auch Requests zu senden, die etwas anlegen, ändern oder
  löschen – **einmal pro Rolle**.
- **Als erwartet festhalten** speichert die Status in `.access.toml` in der Collection.
  Ab dann markiert ein Vergleich jede abweichende Antwort. Klick auf eine Antwort, um
  ihren **erwarteten Status** zu ändern, z. B. auf `403`, wo ein Gast fälschlich `200`
  bekam: Sie bleibt rot, bis der Server repariert ist.

Committe `.access.toml` und prüfe sie in der CI mit
[`clidog access`](../cli.md#zugriffe-von-rollen).

Ein Status sagt wenig über den Inhalt: Vergleiche auch die Größen und öffne im Zweifel
die Antwort. Bei OAuth 2 mit Anmeldung im Browser hat jede Umgebung ihre eigene
Anmeldung, der Browser nimmt aber unter Umständen still das Konto, das dort schon
angemeldet ist. Melde dich dazwischen ab.

## Werte durchprobieren

Was antwortet die API für die IDs 1 bis 200? *Werte durchprobieren …* im Menü eines
Requests oder der Schalter oben unter *Läufe* sendet einen gespeicherten Request einmal
pro Wert:

- **Stelle**: wohin die Werte kommen – in eine Pfad-Variable, einen Query-Parameter,
  einen Wert im JSON-Body, ein Formularfeld, einen Header oder eine Variable, die der
  Request benutzt. Alles andere bleibt wie gespeichert, auch Skripte und Anmeldung.
- **Werte**: ein **Zahlenbereich** (`001` behält seine Nullen) oder eine **Liste** mit
  einem Wert pro Zeile, höchstens 1000. Im JSON-Body bleibt Text Text, und eine Zahl
  bleibt eine Zahl, wenn der Wert eine ist.
- **Pause zwischen Requests** ist anfangs 100 ms, damit kein Server überlastet wird.
  **Anhalten** beendet es nach dem laufenden Request.

Die Tabelle zeigt Status, Größe und Zeit pro Wert. Ab fünf Antworten markiert ein Punkt,
was anders ist als die übrigen: ein seltenerer Status, eine ungewöhnliche Größe unter
Antworten mit demselben Status oder eine viel langsamere Antwort. **Nur Auffälliges**
blendet den Rest aus. Das ist ein Hinweis, kein Urteil – klick auf einen Wert, um seine
Antwort zu sehen.

Diese Requests kommen nicht in den Verlauf. Requests, die etwas anlegen, ändern oder
löschen, tun das einmal pro Wert. Teste nur Server, die du testen darfst.

## Flows: Tests über mehrere Requests

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../images/flow-dark.de.webp">
  <img src="../../images/flow-light.de.webp" alt="Ein Flow, der sich anmeldet, Tee bestellt und wieder storniert, mit den Schritten des letzten Laufs">
</picture>

*Flows* in der Navigation oder *Flows …* im Menü einer Collection zeigt ihre Flows
neben dem Baum der Requests. Ein Flow ist eine kleine TypeScript-Datei, die mehrere
Requests der Collection sendet und die Antworten prüft, z. B. anmelden, eine
Bestellung anlegen und wieder löschen
([was Flows können](../scripting.md#flows)).

- **Neuer Flow …** legt einen mit einem Beispiel an, das den ersten Request sendet. Der
  Editor markiert Fehler und macht beim Tippen Vorschläge: die API, TypeScript, in
  `send('…')` die Requests der Collection mit ihren Ordnern und in `env.get('…')` ihre
  Variablen. **Strg+Leertaste** holt die Vorschläge. Das Plus neben einem Request im
  Baum fügt eine Zeile ein, die ihn sendet.
- **Flow ausführen** und **Alle ausführen** speichern zuerst und laufen dann mit der
  oben rechts gewählten Umgebung. Der letzte Lauf zeigt jeden Test mit seiner Zeit;
  aufgeklappt siehst du Schritte und Requests wie Stationen einer Strecke, mit
  Prüfungen und Log. Ein Klick auf einen Request öffnet ihn mit der Antwort, die er
  bekommen hat. Fehlgeschlagene Tests sind schon aufgeklappt und führen zur Zeile.
- Du kannst einen Flow ungespeichert verlassen, um etwas nachzusehen: Der Text bleibt,
  auch nach einem Neustart.
- **Löschen** legt die Datei in den Papierkorb.

Flows sind Dateien im Ordner `flows` der Collection und kommen so mit ins Git. In der CI
laufen sie über die [Kommandozeile](../cli.md#flows).

## Was Ordner und Collection vererben

Klick auf den Namen einer Collection oder eines Ordners, um ihre Seite als Tab zu
öffnen, neben den Tabs der Requests. (Der Pfeil davor klappt nur auf und zu.) Ungespeicherte Änderungen zeigt ein Punkt im Tab,
**Strg+S** speichert sie. Die Seite hat diese Bereiche:

- **Variablen** für alle Requests darin.
- **Auth:** Requests mit *Erben* nehmen die Auth des innersten Ordners, sonst die der
  Collection.
- **Skripte**, die um jeden Request darin laufen: vor dem Senden von außen nach innen
  (Collection, äußere Ordner, innere Ordner, Request), nach der Response umgekehrt
  ([Skripte](../scripting.md)).
- **Einstellungen**: Zertifikatsprüfung, Weiterleitungen, Zeitlimit und Cookies, die
  genauso vererbt werden ([was sie tun](requests.md#einstellungen)).
- **Docs:** eine Beschreibung in Markdown.

## Nicht gespeicherte Collections

Eine [importierte](import-export.md) Collection liegt zuerst in einem temporären Ordner
und ist in der Seitenleiste als *nicht gespeichert* markiert. Sie verschwindet, wenn du
sie schließt oder die App beendest; die App fragt vorher nach. Mit einem Klick auf
*nicht gespeichert* (oder *Speichern unter …* im Menü) legst du sie in einen Ordner
deiner Wahl.

## Schließen

*Collection schließen* im Menü schließt sie nur in der App; auf der Festplatte ändert
sich nichts.
