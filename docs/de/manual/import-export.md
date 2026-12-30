# Import und Export

[English](../../manual/import-export.md)

<!-- {% raw %} -->

Alle Importe findest du im Menü *Neu* → *Importieren*. Ein Import öffnet sich als neue,
[nicht gespeicherte](collections.md#nicht-gespeicherte-collections) Collection: Probier
sie erst aus und gib ihr dann mit *Speichern unter …* einen Ordner. Was sich nicht
übernehmen ließ, steht nach dem Import in einer Liste.

## Postman

*Postman-Collection …* liest eine exportierte Collection (JSON, v2.1 oder v2.0): Ordner,
Requests, Header, Bodys, Auth, Variablen, Pfadvariablen und ausgeschaltete
Query-Parameter. Skripte und Tests werden übernommen, wie sie sind, und laufen mit dem
Objekt `pm` ([Skripte aus Postman und Bruno](../scripting.md#skripte-aus-postman-und-bruno)).

## Insomnia

*Insomnia-Export …* liest Insomnias Exporte im Format 5 (YAML, ab Insomnia 11) und im
Format 4 (JSON oder YAML): Request-Gruppen als Ordner mit Variablen und Auth, Requests in
Insomnias Reihenfolge mit Query-Parametern, Headern, Bodys, Auth und der Einstellung für
Weiterleitungen. Die Basis-Umgebung liefert die Variablen der Collection, ihre
Unterumgebungen werden Umgebungen. Aus `{{ _.name }}` wird `{{name}}`. Vorlagen-Tags wie
`{% response … %}` haben kein Gegenstück: Sie bleiben als Text stehen und werden
aufgelistet. Skripte werden übernommen, wie sie sind; `insomnia` ist dasselbe Objekt wie
Postmans `pm`. gRPC-, WebSocket- und Socket.IO-Requests und Header von Ordnern werden
nicht importiert, aber aufgelistet; Antwort-Beispiele, Unit-Tests, Mock-Server und
Cookies entfallen.

## HAR (Aufzeichnung aus dem Browser)

*HAR-Datei …* liest eine Aufzeichnung aus den Entwicklertools des Browsers (*Netzwerk* →
*Alles als HAR speichern*): ein Request pro Eintrag, in der aufgezeichneten Reihenfolge,
mit Headern und Body. Sagt die Datei, was die Einträge waren (Chrome, Edge), werden nur
XHR/Fetch-Requests übernommen, also die API-Aufrufe; Bilder, Skripte und Ähnliches werden
nur gezählt. Header, die das Programm selbst setzt (`Host`, `Content-Length` …), entfallen.
Eine Aufzeichnung kann Cookies und Tokens enthalten: Prüfe die Header, bevor du die
Collection teilst.

## Bruno

*Bruno-Collection (Ordner) …* liest den Ordner einer Bruno-Collection
(`.bru`-Dateien): Ordner mit ihren Einstellungen, Requests, Umgebungen (Secrets als solche
markiert, ohne Werte), Pfad- und Query-Parameter, Skripte und Tests. Brunos
`assert`-Blöcke werden zu Tests.

## OpenAPI

*OpenAPI-Beschreibung …* liest eine Beschreibung in OpenAPI 3 oder Swagger 2.0
(JSON oder YAML): ein Request pro Operation, in Ordnern nach Tag (mit dessen Beschreibung als Docs). Der erste Server
wird zur Collection-Variable `baseUrl`. Gibt es mehrere, wird jeder zusätzlich zu einer
Umgebung mit eigener `baseUrl`, und du wechselst oben rechts zwischen ihnen.

- **Parameter:** Pfadparameter und nötige Query-Parameter werden zu `{{variablen}}` des
  Requests, mit Beispiel, Standardwert oder erstem erlaubten Wert. Optionale stehen in der
  Liste, sind aber ausgeschaltet, ebenso die weiteren Werte einer Liste. Cookies werden zu
  einem `Cookie`-Header.
- **Bodys** werden mit dem Beispiel der Beschreibung gefüllt oder mit einem, das aus den
  Typen gebaut wird. Gibt es eine Auswahl, nimmt die App JSON. Weitere Beispiele, Varianten
  und Formate stehen in den Docs.
- **Docs** des Requests nennen Parameter, Body-Felder und alle Antworten mit Typ, erlaubten
  Werten, Grenzen und Beschreibung und markieren, was veraltet ist.
- **Beispiele** enthalten die Antworten aus der Beschreibung. Nennt sie nur die Typen, wird
  daraus ein Beispiel gebaut.
- **Antworten**, die du bekommst, prüft die App gegen die Beschreibung: siehe
  [Antworten prüfen](#antworten-prüfen).
- **Auth** kommt aus den Security-Schemes, mit Platzhaltern wie `{{token}}` oder
  `{{clientId}}` (trag die Werte in einer Umgebung ein). Auth, die sich die meisten
  Operationen oder alle Requests eines Ordners teilen, steht an der Collection oder am
  Ordner, und die Requests erben sie. Braucht ein Request zusätzlich einen API-Key, kommt
  dieser als Header oder Query-Parameter dazu. Bei mehreren API-Keys heißt jede Variable
  wie ihr Security-Schema.
- **Mehrere Dateien:** Teile in anderen JSON- oder YAML-Dateien (`$ref: ./pets.yaml`)
  liest die App mit. Bei einer Datei auf deinem Rechner sind das Dateien mit relativem
  Pfad, bei einer URL Dateien auf demselben Server, mit derselben Anmeldung. Sonst wird
  nichts geöffnet oder aufgerufen.

Nicht übernommen, aber nach dem Import genannt: Dateien, die fehlen oder woanders liegen,
eine zweite Anmeldung, die kein API-Key ist (z. B. ein Client-Zertifikat), sowie Webhooks
und Callbacks, die der Server sendet.

Bei OAuth 2 kommen Adressen und Scopes aus der Beschreibung. In zwei Fällen musst du
nachsehen, die App sagt es dir nach dem Import: Der veraltete *Implicit*-Ablauf hat keine
Token-URL (die App nimmt stattdessen die Anmeldung im Browser und schlägt die übliche
Adresse vor), und *OpenID Connect* nennt nur die Adresse, unter der die anderen stehen.

### Antworten prüfen

Jede Antwort auf einen importierten Request wird mit der Beschreibung verglichen, ganz ohne
Skript. Das Ergebnis steht neben der Antwort im Tab **Schema**:

- **Fehler:** ein Status, der nicht dokumentiert ist, ein fehlendes Pflichtfeld, ein anderer
  Typ, ein nicht erlaubter Wert, ein Feld, das die Beschreibung ausschließt, oder kein JSON,
  wo JSON dokumentiert ist.
- **Hinweise:** `null` in einem optionalen Feld, für das `null` nicht dokumentiert ist, und
  Felder, die niemand dokumentiert hat. Die Antwort bleibt gültig, aber oft
  fallen so Daten auf, die den Server nicht verlassen sollten. Auch ein Feld, das als *write
  only* beschrieben ist, etwa ein Passwort, zählt dazu.

Längen, Muster und Formate (`date`, `email` …) prüft die App nicht, ebenso wenig Header und
Antworten, die kein JSON sind.

Schalte in einem Lauf **Antworten gegen die OpenAPI-Beschreibung prüfen** ein: Jeder Request
bekommt dann den Test *OpenAPI schema*, der bei Fehlern scheitert, nicht bei Hinweisen. Auf
der Kommandozeile ist das `clidog run … --check-schema`. Flows prüfen das nicht.

Was die Beschreibung sagt, merkt sich die App in `.schema.json` in der Collection; committe
die Datei. Eine Collection, die mit Version 0.7 oder älter importiert wurde, bekommt sie mit
dem nächsten *Aus Quelle aktualisieren*, ebenso neue Stände der Beschreibung.

## WSDL (SOAP)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../images/soap-dark.de.webp">
  <img src="../../images/soap-light.de.webp" alt="Ein SOAP-Request mit seinem XML-Umschlag; in der Antwort ist der Wert von grams gewählt, um ihn als Test zu prüfen oder als Variable zu übernehmen">
</picture>

*WSDL-Beschreibung (SOAP) …* liest die Beschreibung eines SOAP-Dienstes (WSDL 1.1). Meist
findest du sie unter der Adresse des Dienstes mit `?wsdl`. Diese Adresse geht auch über
*Von einer URL …*. Jede Operation wird ein `POST`-Request mit dem kompletten XML-Umschlag
und Beispielwerten, du änderst nur noch die Werte.

- **Adresse:** Der Server wird zur Collection-Variable `baseUrl`. Bietet der Dienst mehrere
  Ports an, z. B. SOAP 1.1 und 1.2, wird jeder ein Ordner.
- **Header:** `Content-Type` und `SOAPAction` sind so gesetzt, wie die SOAP-Version sie
  braucht.
- **Docs** nennen die Felder mit Typ und erlaubten Werten. Alles ohne `*` darf fehlen. Gibt
  es Alternativen, steht die erste im XML.
- **Beispiele** enthalten die Antwort, die die Beschreibung verspricht.
- **Mehrere Dateien:** Schemas in anderen Dateien (`.xsd`) liest die App mit, wie die Teile
  einer OpenAPI-Beschreibung und mit denselben Grenzen.

Nicht übernommen, aber nach dem Import genannt: Dateien, die fehlen oder woanders liegen,
Ports ohne SOAP über HTTP und *WS-Security*. Benutzername und Passwort kannst du von Hand in
`soap:Header` ergänzen, mit Variablen für die Werte. Signierte oder verschlüsselte
Nachrichten, Anhänge (MTOM) und WSDL 2.0 gehen nicht. Bei alten Diensten im Stil
*RPC/encoded* ist das XML ein Anfang, dem eventuell noch Typangaben fehlen.

## Von einer URL

*Von einer URL (OpenAPI, WSDL, Postman) …* lädt eine Beschreibung oder Collection herunter (alle
Dateiformate oben) und importiert sie, z. B.
`https://petstore3.swagger.io/api/v3/openapi.json`. Ein relativer Server (`/api/v3`) bezieht
sich auf diese URL.

Verlangt der Server eine Anmeldung (HTTP Basic), fragt die App nach Benutzername und
Passwort. Mit dem Haken *Zugangsdaten für spätere Updates merken* werden sie bei den
[Secrets](environments.md#secrets) der Collection gespeichert: verschlüsselt und nur für
deren Empfänger lesbar. So kann auch dein Team aktualisieren, ohne sie zu kennen. Gesendet
werden sie nur an den Server, für den du sie eingegeben hast. Unter *Empfänger der Secrets*
kannst du sie wieder vergessen lassen. Für die Requests selbst legst du die Zugangsdaten
als Variablen an.

## Eine importierte Collection aktualisieren

Hat sich die API geändert, musst du nicht neu importieren: *Aus Quelle aktualisieren* im
Menü der Collection vergleicht sie mit einer neueren Fassung, *Von einer URL …* (die letzte
Adresse ist vorgeschlagen) oder *Aus einer Datei …*. Du siehst, was sich ändern würde,
**bevor etwas geschrieben wird**; *Änderungen übernehmen* schreibt es.

- **Neue** Requests kommen in ihren Ordner.
- Name, Methode und URL, Header, Body und Docs eines Requests **folgen der Quelle, außer du
  hast sie geändert**. Ein Klick auf den Eintrag zeigt vorher und nachher.
- Unterscheiden sich deine Fassung und die der Quelle, stehen beide nebeneinander. **Deine
  bleibt**, außer du wählst *Quelle nehmen*. Einmal entschieden, fragt die App erst wieder,
  wenn sich die Quelle ändert.
- **Auth, Variablen, Skripte, Einstellungen, Beispiele, Umgebungen und Flows werden nie
  geändert.** Variablen, die in der Quelle neu sind, kommen dazu.
- Requests, die es **in der Quelle nicht mehr gibt**, bleiben und werden aufgelistet, damit
  du sie selbst löschen kannst. Ein Request, den du gelöscht hast, kommt nicht zurück.

Collections, die vor Version 0.4 importiert wurden, kennen ihre Quelle noch nicht: Das erste
Update ergänzt Neues und zeigt dir jeden Unterschied zur Entscheidung; danach läuft es wie
beschrieben.

Zusammengehörige Requests erkennt die App an Methode und Pfad. Ändert sich der Pfad, legt
das Update einen neuen Request an. Dazu dient die Datei `.source.toml`
([Format](../../format/v1.md#source-of-an-import), Englisch); committe sie mit. Zugangsdaten
stehen nie darin, sondern verschlüsselt bei den Secrets.

## cURL

- *cURL-Befehl einfügen …* macht aus einem cURL-Befehl, z. B. aus einer API-Doku oder den
  Entwicklertools des Browsers (*Als cURL kopieren*), einen neuen, nicht gespeicherten
  Request. Optionen ohne Gegenstück werden genannt.
- *Als cURL kopieren* im Request-Editor macht das Umgekehrte.

## Export nach Postman

*Als Postman-Collection exportieren …* im Menü einer Collection schreibt sie als
Postman-Collection (v2.1), z. B. für jemanden, der Postman benutzt. Enthalten sind Ordner,
Requests, Header, Bodys, Auth, Variablen, Skripte (wie geschrieben) und die Einstellungen
für Weiterleitungen, Zertifikate und Cookies von Ordnern und Requests. **Werte von Secrets
werden nie geschrieben**: Secrets werden ohne Wert exportiert. Was in Postman keinen Platz
hat (Zeitlimits und die Einstellungen der Collection selbst), wird danach aufgelistet.
Importierst du die Datei wieder, bekommst du dieselbe Collection.

## Export als Playwright-Tests

*Als Playwright-Tests exportieren …* im Menü einer Collection schreibt eine `.spec.ts`-Datei
für [Playwright](https://playwright.dev), für Teams, die Playwright schon in der CI haben und
ihre API-Tests dort mitlaufen lassen wollen. Jeder Request wird ein Test (Ordner werden zu
`test.describe`), der ihn mit Playwrights `request` so sendet wie diese App:

- **Variablen** der Collection, der **gewählten Umgebung**, der Ordner und Requests, mit
  derselben Rangfolge; `{{variablen}}` und Pfadvariablen werden beim Lauf ausgefüllt.
- **Auth:** Basic, Bearer und API-Key (vererbt wie hier).
- **Bodys:** JSON, Text, Formular, Multipart, GraphQL und Dateien. Relative Dateipfade
  beziehen sich auf den Ordner in `COLLECTION_DIR` (Standard: wo Playwright läuft).
- **Skripte** laufen mit derselben API (`req`, `res`, `env`, `test`, `expect`); `test` und
  `expect` sind in beiden im Jest-Stil. Ein Status ab 400 lässt den Test scheitern, wie im
  Runner (`ALLOW_ERROR_STATUS` oben in der Datei ändert das).
- **Flows** werden eigene Tests unter `Flows`; nur sie startest du mit
  `npx playwright test --grep Flows`. `send`, `step`, `test.each`, `retries` und `dataFile`
  funktionieren wie hier. Datendateien werden nicht kopiert, sondern aus dem Ordner `flows`
  in `COLLECTION_DIR` gelesen; der muss also auf die Collection zeigen.

**Secrets werden nie geschrieben.** Ein Secret wird stattdessen aus einer Umgebungsvariable
des Prozesses gelesen (`apiToken` → `API_TOKEN`), und eine `.env.example` neben der Datei
nennt sie alle (eine vorhandene bleibt). Setze sie in der CI oder in einer `.env`, die du
nicht committest.

Grenzen, die nach dem Export aufgelistet werden: OAuth 2, Digest und AWS werden nicht
gesendet. Skripte für die API von Postman oder Bruno (`pm`, `bru`) bleiben nur als Kommentar
in der Datei, ebenso Flows mit einem Syntaxfehler oder einem `await` außerhalb ihrer Tests.
Von Skripten gesetzte Variablen gelten für die späteren Tests der Datei, solange diese
bestehen; nach einem fehlgeschlagenen Test fängt Playwright neu an. Starte die Tests mit
`npx playwright test` (braucht `@playwright/test`, für API-Tests aber keinen Browser).

<!-- {% endraw %} -->
