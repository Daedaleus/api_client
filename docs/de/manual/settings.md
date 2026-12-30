# Einstellungen

[English](../../manual/settings.md)

*Einstellungen* in der Navigation links öffnet die Einstellungen der App. Sie
gehören zu diesem Rechner, nicht zu einer Collection, und gelten für jeden Request
jeder Collection. Gespeichert werden sie in `settings.toml` im
Konfigurationsordner der App, nie in einer Collection. Sie landen also nicht im
Git. Daneben liegt dein Schlüssel für [Secrets](secrets.md). Der Ordner heißt
`io.github.daedaleus.cdog`:

| System | Wo |
|---|---|
| Windows | `%APPDATA%` |
| Linux | `~/.config` |
| macOS | `~/Library/Application Support` |

Bis Version 0.5 hieß er `io.github.daedaleus.apiclient`. CDog benennt ihn beim ersten
Start um und behält alles, was darin liegt.

## Sprache

Deutsch oder Englisch. Ohne eigene Wahl richtet sich die App nach dem
Betriebssystem.

## Darstellung

*Hell oder dunkel* richtet sich nach dem Betriebssystem, solange du nichts anderes
wählst. *Farben* wechselt zwischen den eigenen Farben von CDog und den klassischen
bis Version 0.4.0.

## Schlüssel für Secrets

*Schlüssel verwalten …* zeigt die age- und SSH-Schlüssel, mit denen die App
[Secrets](secrets.md) öffnet, und [fügt weitere
hinzu](secrets.md#vorhandene-schlüssel-benutzen).

## Über CDog

Zeigt die Version und führt zum Handbuch, zum Quellcode, zur neuesten Version, zum
Melden von Fehlern und Ideen und zur Lizenz.

*Beim Start nach einer neuen Version sehen* fragt GitHub einmal pro Start, welche
Version die neueste ist, über den Proxy aus den Einstellungen. Gibt es eine
neuere, sagt das eine Zeile oben im Fenster; heruntergeladen oder installiert wird
nichts. Die Anfrage enthält nichts über dich oder deine Collections, nur Name und
Version des Programms wie jeder Request. Ausgeschaltet fragt die App nie.

## Netzwerk

**Proxy**

| Auswahl | Was passiert |
|---|---|
| Wie im System eingestellt | Die Proxy-Einstellungen des Betriebssystems und die Variablen `HTTP_PROXY`, `HTTPS_PROXY`, `NO_PROXY` (Standard). |
| Kein Proxy | Jeder Request geht direkt an den Server. |
| Eigener Proxy | Requests laufen über die Proxy-URL, die du einträgst (`http://…`, `https://…` oder `socks5://…`). *Ohne Proxy für* nennt Hosts, die direkt erreicht werden, durch Kommas getrennt (z. B. `localhost,.internal`). |

Ein HTTP-Proxy kann `grpc://` (gRPC ohne TLS) nicht weiterleiten: Trag solche
Server unter *Ohne Proxy für* ein. `grpcs://` und SOCKS-Proxys funktionieren.

**Zusätzliche CA-Zertifikate** – PEM- oder DER-Dateien mit Zertifikaten von
Zertifizierungsstellen, denen die App zusätzlich zu denen des Systems vertrauen
soll, z. B. der CA deiner Firma für interne Server. Eine PEM-Datei darf mehrere
Zertifikate enthalten.

**Client-Zertifikate (mTLS)** – für Server, die ein Zertifikat von dir verlangen.
Jeder Eintrag hat

- einen **Host**: `api.internal`, `api.internal:8443` (nur dieser Port) oder
  `*.internal` (alle Subdomains); der erste passende Eintrag gilt,
- das **Zertifikat**: eine PEM-Datei (Zertifikatskette, der Schlüssel darf in
  derselben Datei stehen) oder eine PKCS#12-Datei (`.p12`, `.pfx`) mit Zertifikat
  und Schlüssel,
- den **Schlüssel**: eine eigene PEM-Datei, falls er nicht in der
  Zertifikatsdatei steht,
- bei Bedarf eine **Passphrase** für einen verschlüsselten PEM-Schlüssel
  (`ENCRYPTED PRIVATE KEY`) oder die PKCS#12-Datei. Sie wird nur verschlüsselt mit
  deinem eigenen age-Schlüssel gespeichert, demselben wie für
  [Secrets](environments.md), nie im Klartext. Schlüssel, die auf die alte
  OpenSSL-Art verschlüsselt sind (`Proc-Type: 4,ENCRYPTED`), werden abgelehnt;
  wandle sie mit `openssl pkcs8 -topk8 -in key.pem -out key-pkcs8.pem` um.

Einstellungen werden vor dem Speichern geprüft: Eine ungültige Proxy-URL oder eine
Zertifikatsdatei, die sich nicht lesen lässt, wird mit Begründung abgelehnt, und es
gelten weiter die alten Einstellungen. Lassen sich gespeicherte Einstellungen beim
Start nicht anwenden (z. B. weil eine Zertifikatsdatei verschoben wurde), gehen
Requests mit den Standardwerten raus, und eine Meldung nennt den Grund.
