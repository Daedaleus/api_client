# Requests

[English](../../manual/requests.md)

<!-- {% raw %} -->

## Methode und URL

Jede Methode ist möglich, auch ungewöhnliche wie `PROPFIND`. Die URL darf überall
`{{variablen}}` enthalten ([Variablen](environments.md)).

## Params

Der Bereich *Params* zeigt zwei Tabellen:

- **Query-Parameter** – die Paare `?name=value` der URL. Tabelle und URL bleiben gleich:
  Tippst du in der einen, ändert sich die andere. Ein ausgeschalteter Parameter
  verschwindet aus der URL, bleibt aber beim Request (wird nicht gesendet) und lässt sich
  wieder einschalten.
- **Pfadvariablen** – ein Abschnitt des Pfads, der mit einem Doppelpunkt beginnt, wie in
  `{{baseUrl}}/users/:id`, bekommt ein eigenes Feld für seinen Wert. Beim Senden wird `:id`
  durch den Wert ersetzt (er darf `{{variablen}}` enthalten). Ein Port wie
  `localhost:8080` ist keine Pfadvariable.

## Headers

Zeilen mit Name und Wert; ausgeschaltete bleiben erhalten, werden aber nicht gesendet.
Namen und Werte dürfen `{{variablen}}` enthalten. Ein JSON- oder Text-Body bekommt
automatisch den passenden `Content-Type`, außer du setzt selbst einen.

*Als Text bearbeiten* macht aus der Tabelle Text mit einem `Name: Wert` pro Zeile. Das ist
praktisch, um viele Header auf einmal einzufügen, z. B. aus den Entwicklertools des
Browsers. Eine Zeile mit `//` am Anfang ist ausgeschaltet; `name=wert` geht auch. *Als
Tabelle bearbeiten* wechselt zurück. Dasselbe gibt es für Query-Parameter und
Formularfelder.

## WebSocket

Bei einer URL mit `ws://` oder `wss://` (auch aus einer Variable) wird aus *Senden*
*Verbinden*. Header, Auth, Cookies, Zertifikate und Proxy funktionieren wie bei anderen
Requests, nur Digest nicht. Der Bereich unter dem Request zeigt, wie lange die Verbindung
steht, und protokolliert die Nachrichten beider Richtungen mit Zeit und Größe, bei binären
nur die Größe. Er behält die letzten 1000 Einträge und wird nicht gespeichert. Unter dem
Protokoll schreibst du die Nachricht; *Nachricht senden* (oder **Strg+Enter**) sendet sie
als Text mit ausgefüllten `{{variablen}}`. Sie ist dasselbe wie der *Body* des Requests, wo
du auch JSON oder GraphQL wählen kannst.

Ein WebSocket-Request wird wie jeder andere gespeichert, sein Body ist die Nachricht.
Skripte laufen nicht, Verbindungen stehen nicht im Verlauf, und Läufe und Flows können sie
nicht benutzen. Schließt du den Tab, endet die Verbindung.

### SignalR-Hubs

Für einen SignalR-Hub (ASP.NET Core) schreibst du seine Adresse mit `signalr://` statt
`http://` oder mit `signalrs://` statt `https://`, z. B. `signalrs://shop.example/chathub`.
*Verbinden* fragt den Hub, wie die Verbindung aufgebaut wird, und einigt sich mit ihm auf
das Protokoll. Die App hält die Verbindung auch offen.

Eine Nachricht ruft eine Methode des Hubs auf, mit Name und Argumenten in JSON:

```json
{"target": "SendMessage", "arguments": ["Alice", "Hallo"]}
```

Die Antwort trägt dieselbe `invocationId`. Die App nummeriert sie, wenn du keine eigene
schreibst. Bei einer Methode, die ihre Ergebnisse streamt, ergänzt du `"type": 4`. Was der
Hub bei dir aufruft, steht als empfangen im Protokoll, Pings nicht.

Verweist der Hub auf einen anderen Server (Azure SignalR Service), verbindet sich die App
dort mit dem Token, das sie bekommen hat. Deine eigenen Header gehen nicht dorthin. Hubs,
die nur die binäre Form sprechen, etwa die von Blazor-Server-Apps, lehnen die Verbindung
ab. Bei ihnen liest du mitgeschnittene Nachrichten, wie im nächsten Abschnitt beschrieben.

## SignalR- und Blazor-Nachrichten

Blazor-Server-Apps und andere SignalR-Hubs sprechen über einen WebSocket, meist in einem
binären Format, das ein Proxy oder die Entwicklertools des Browsers als Zeichensalat zeigen.
*Neu ▸ SignalR-/Blazor-Nachricht lesen …* macht es lesbar: Füge eine oder mehrere
Nachrichten als Hex, Base64 oder JSON ein und wähle *Lesen*. Auch eine ganze Aufzeichnung
geht, die Nachrichten stehen dann einzeln in einer Liste.

- Jede Nachricht zeigt, was sie ist, welche Methode sie aufruft und mit welchen Argumenten.
- Bei Blazor haben die Argumente Namen. Ein Klick oder eine Eingabe ist ein
  `BeginInvokeDotNetFromJS` mit `DispatchEventAsync`: `eventName` sagt, was passiert ist, und
  `eventHandlerId`, für welchen Handler der Seite es gilt.
- `JS.RenderBatch` ist, was der Server auf der Seite ändert: Neue Teile erscheinen als HTML,
  mit den Ids ihrer Event-Handler.

Kopiere die Bytes der Nachricht, nicht den dafür angezeigten Text, und zwar ab dem ersten
Byte: Jede binäre Nachricht beginnt mit ihrer Länge. Nichts davon wird irgendwohin gesendet
oder gespeichert. Die Aufrufe von Blazor sind intern und können sich mit der Version ändern;
was die App nicht kennt, zeigt sie, wie es ist. Wie du dich selbst mit
einem Hub verbindest, steht unter [SignalR-Hubs](#signalr-hubs).

## gRPC

Eine URL wie `grpc://localhost:50051/shop.Orders/Get` ruft die Methode `Get` des Dienstes
`shop.Orders` auf, `grpcs://` tut das mit TLS. Der Body (JSON) ist die Nachricht, Header
werden als Metadaten gesendet.

**Methoden …** in der URL-Leiste zeigt neben dem Request, was sich aufrufen lässt. Die URL
braucht also nur den Server (`grpc://localhost:50051`). Wählst du eine Methode, ergänzt die
App die URL und füllt einen leeren Body mit einer Beispielnachricht; was du geschrieben
hast, bleibt.

Welche Methoden es gibt und wie die Nachrichten aussehen, erfährt die App

1. aus den `.proto`-Dateien im Ordner `protos` der Collection (Importe beziehen sich auf
   ihn), sonst
2. vom Server selbst, wenn er *Server Reflection* anbietet. Dann fragt ihn die App vor jedem
   Aufruf, mit denselben Metadaten.

Die Liste zeigt beides zusammen und sagt, woher das Schema kommt. Sie bleibt offen, bis du
sie schließt, damit du eine Methode nach der anderen ausprobieren kannst.

Die Antwort erscheint als JSON. Der gRPC-Status steht im Header `grpc-status`; angezeigt wird
der HTTP-Status mit derselben Bedeutung (`NOT_FOUND` → 404), damit Tests und Läufe wie
gewohnt funktionieren. Scheitert ein Aufruf ohne Nachricht, nennt der Body den Grund.

Streams: Nimmt die Methode mehrere Nachrichten, schreib sie als Liste. Gibt sie mehrere
zurück, erscheinen sie als Liste, sobald der Server fertig ist; ein Stream ohne Ende läuft
ins Zeitlimit. Digest, AWS, Cookies und der Export als cURL oder Code gehen mit gRPC nicht.

## Body

| Art | Was gesendet wird |
|---|---|
| Keiner | Kein Body. |
| JSON | Der Text, wie er dasteht (beim Tippen auf gültiges JSON geprüft), `Content-Type: application/json`. |
| Text | Der Text, wie er dasteht, `Content-Type: text/plain`. Auch für XML und SOAP; deren `Content-Type` setzt du unter *Headers* (ein [WSDL-Import](import-export.md#wsdl-soap) macht das selbst). |
| Formular | URL-kodierte Felder (`application/x-www-form-urlencoded`). |
| Multipart | Textfelder und Dateien (`multipart/form-data`). |
| GraphQL | Query, Variablen (ein JSON-Objekt) und Operationsname als das JSON, das GraphQL-Server erwarten, `application/json`. Stell die Methode auf `POST`, das wollen die meisten Server. |
| Datei | Der Inhalt einer Datei, unverändert. |

JSON- und Text-Bodys sind farbig; ob ein Text XML, HTML oder JSON ist, erkennt die App am
Anfang. `{{variablen}}` haben eine eigene Farbe; `{{` schlägt sie vor, und die Maus darauf zeigt
ihren Wert ([mehr dazu](environments.md#variablen)). XML wird beim Tippen geprüft; nach `<`
schlägt der Editor die Elemente vor, die im Text schon vorkommen, nach `</` das End-Tag.

Dateipfade dürfen relativ sein: Sie beginnen im Ordner der Collection. So funktioniert der
Request bei allen im Team, die die Dateien am selben Platz haben.

## Auth

| Art | Was passiert |
|---|---|
| Erben | Die Auth des innersten Ordners, der eine setzt, sonst die der Collection. |
| Keine | Keine Anmeldung, auch wenn Ordner oder Collection eine setzen. |
| Basic | Benutzername und Passwort als `Authorization: Basic …`. |
| Bearer-Token | `Authorization: Bearer <token>`. |
| API-Key | Ein Header oder Query-Parameter mit dem Schlüssel. |
| Digest | Benutzername und Passwort (HTTP Digest, MD5 oder SHA-256): Der Request geht zuerst ohne Zugangsdaten raus; antwortet der Server mit 401 und einer Digest-Aufgabe, wird er mit der Lösung noch einmal gesendet. |
| AWS Signature v4 | Access Key ID, Secret Access Key, bei Bedarf Session-Token, Region und Service (z. B. `execute-api`, `s3`): Der Request wird direkt vor dem Senden signiert. Datei- und Multipart-Bodys sind nicht Teil der Signatur (`UNSIGNED-PAYLOAD`, das akzeptiert S3). |
| OAuth 2 | Ein Token wird geholt und als Bearer-Token gesendet: *Client Credentials*, *Authorization Code* mit Anmeldung im Browser (mit PKCE) oder *Benutzername und Passwort*, wie es ältere und firmeninterne Server noch nutzen. Alle Requests mit denselben Einstellungen nutzen dasselbe Token, bis es abläuft, siehe unten. |

Leg Zugangsdaten als [Secrets](environments.md#secrets) an und schreib `{{token}}` in die
Auth-Felder. Dann stehen sie nie im Klartext in einer Datei.

**OAuth-2-Tokens** liegen nur im Arbeitsspeicher, nie in einer Variable oder Datei. Eine
Anmeldung reicht für alle Requests einer Umgebung, auch für solche, die weniger Scopes
brauchen. Braucht ein Request einen weiteren Scope, meldet er sich dafür an. Sagt der
Server nicht, wie lange ein Token gilt, wird es eine Minute lang wiederverwendet, nach
einer Anmeldung im Browser bis zum Schließen der App.

## Variablen

Variablen nur für diesen Request. Sie gelten vor allen anderen außer denen, die Skripte
setzen ([welcher Wert gilt](environments.md#welcher-wert-gilt)).

## Einstellungen

**TLS-Zertifikat prüfen:** standardmäßig an. Ausgeschaltet (pro Request, Ordner oder
Collection) wird jedes Zertifikat akzeptiert; das ist nur für Testserver mit
selbstsignierten Zertifikaten gedacht. Solange es aus ist, bleibt eine Warnung sichtbar.

**Weiterleitungen:** Standardmäßig folgt die App ihnen (bis zu 10) und zeigt die letzte
Antwort. *Nicht folgen* zeigt die Weiterleitung selbst (3xx mit ihrem Header `Location`).

**Zeitlimit:** wie viele Sekunden der ganze Request dauern darf, einschließlich Lesen der
Antwort; Standard ist 30. Dauert er länger, scheitert er mit einer Zeitüberschreitung.

**Cookies:** standardmäßig an, siehe [Cookies](#cookies). *Aus* sendet weder die Cookies der
Collection noch behält es die, die der Server setzt.

Alle diese Einstellungen werden vererbt: Ein Request mit *Erben* (oder leerem Zeitlimit)
nimmt den innersten Ordner, der etwas festlegt, sonst die Collection, sonst den Standard.
Ordner und Collection legen sie in ihrem Bereich *Einstellungen* fest.

## Cookies

Cookies, die ein Server setzt, werden behalten (ein Vorrat pro Collection und einer für
Requests ohne Collection) und mit den folgenden Requests gesendet, wie es ein Browser tut:
an die passende Domain und den passenden Pfad, nicht nach ihrem Ablauf, `Secure`-Cookies nur
über HTTPS (oder an den eigenen Rechner). Eine Anmeldung, die ein Sitzungs-Cookie setzt,
wirkt also für die Requests danach, auch wenn das Cookie mit einer Weiterleitung kommt. Die
Kommandozeile behält Cookies während eines Laufs.

Cookies überstehen einen Neustart: Sie bleiben auf deinem Rechner, im Datenordner der App und
mit deinem eigenen Schlüssel verschlüsselt, nie in der Collection. Das gilt auch für
Sitzungs-Cookies; eine Anmeldung hält also, bis der Server sie beendet oder du das Cookie
löschst. Bei importierten, noch nicht gespeicherten Collections bleiben sie nur im
Arbeitsspeicher. Setzt du an einem Request selbst einen `Cookie`-Header, ersetzt er für diesen
Request die gespeicherten Cookies.

*Cookies …* im Menü einer Collection (oder *Cookies ansehen …* unter *Einstellungen* eines
Requests, auch ohne Collection) zeigt sie mit Name, Wert, Domain, Pfad und Ablauf. Dort kannst
du Cookies hinzufügen, bearbeiten und löschen oder alle löschen, z. B. um dich neu anzumelden.

## Beispiele

*Als Beispiel speichern* an einer Antwort hebt sie beim Request auf, mit Status, Headern und
ganzem Body, z. B. die Antwort auf eine erfolgreiche Anmeldung und die auf ein falsches
Passwort. Der Bereich *Beispiele* eines gespeicherten Requests listet sie auf; wähle eines, um
es wie eine Antwort anzusehen, oder lösche es. Beispiele stehen in einer Datei neben dem
Request (`login.examples.toml`), werden also mit der API versioniert und geprüft. Aufheben
lassen sich nur Antworten mit Text (keine Bilder oder anderen binären Daten). Gespeicherte
Antworten aus Postman werden als Beispiele importiert und auch wieder exportiert.

## Antworten vergleichen

*Vergleichen* neben den Headern der Antwort zeigt, was sich gegenüber einer früheren
Antwort geändert hat: Rote Zeilen gab es nur vorher, grüne sind neu. Wähle, womit du
vergleichst: mit den letzten fünf Antworten in diesem Tab, mit Uhrzeit und Umgebung, oder
mit einem Beispiel des Requests. Für *Dev* gegen *Prod* sendest du also, wechselst die
Umgebung und sendest noch einmal. Die Reihenfolge der Felder in JSON zählt nicht, und
Header mit Unterschieden stehen auch dabei.

## Docs

Wofür ein Request da ist, welche Parameter er erwartet, wie er in einen Ablauf passt: in
Markdown (Überschriften, Listen, `code`, Tabellen, Links). *Vorschau* zeigt es formatiert,
*Bearbeiten* den Text. Ordner und Collection haben auf ihrer Seite eigene *Docs*. Der Text
steht in der Datei des Requests, Ordners oder der Collection und wird mit der API versioniert
und geprüft.

Importierte Collections behalten ihre Dokumentation: Beschreibungen aus Postman und Insomnia,
`docs`-Blöcke aus Bruno, Beschreibungen aus OpenAPI; der Postman-Export schreibt sie zurück.
Docs von anderen werden sicher angezeigt: HTML und Skripte darin werden entfernt, Bilder nicht
geladen (dafür müsste ein Server angefragt werden), und Links öffnen sich nicht in der App.
Ihre Adresse siehst du, wenn du mit der Maus darauf zeigst.

## Skripte

TypeScript oder JavaScript vor dem Request und nach der Response, mit Tests: siehe
[Skripte und Tests](../scripting.md).

## Als cURL oder Code kopieren

*Als cURL kopieren* legt den Request als cURL-Befehl in die Zwischenablage, mit ausgefüllten
Variablen und geerbter Auth. *Als Code …* daneben kopiert ihn als Code: JavaScript (`fetch`
oder axios), Python (`requests`), Go (`net/http`) oder HTTPie. Weiterleitungen, Zeitlimit und
eine ausgeschaltete Zertifikatsprüfung kommen mit; Dateien stehen mit ihrem Pfad darin. Ein
OAuth-2-Token wird dafür nie geholt, im Code steht stattdessen ein Platzhalter. Eine AWS
Signature v4 entsteht beim Kopieren, der kopierte Request gilt also ein paar Minuten. Digest
braucht die Aufgabe des Servers: cURL (`--digest`), HTTPie und Python (`HTTPDigestAuth`) lösen
sie selbst; bei JavaScript und Go sagt ein Kommentar, dass du es ergänzen musst.

<!-- {% endraw %} -->
