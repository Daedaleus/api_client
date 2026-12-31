# Handbuch

[English](../../manual/README.md)

<!-- {% raw %} -->

So arbeitest du mit CDog (kurz für *Courierdog*), dem API-Client für den
Desktop, dessen Collections einfache Dateien in einem Ordner sind – gemacht für
Git, direkt neben deinem Code. Kein Konto, keine Cloud: Alles bleibt auf deinem
Rechner.

> Die App ist noch in einem frühen Stadium. Downloads für Windows, Linux und
> macOS: [neueste Version](https://github.com/Daedaleus/api_client/releases/latest);
> oder selbst bauen
> ([CONTRIBUTING.md](https://github.com/Daedaleus/api_client/blob/main/CONTRIBUTING.md), Englisch).

## Inhalt

1. [Erste Schritte](getting-started.md) – das Fenster, ein erster Request, die
   Antwort lesen.
2. [Requests](requests.md) – URL, Parameter und Pfadvariablen, Header, Bodys,
   Auth, Einstellungen.
3. [Collections](collections.md) – Collections und Ordner auf der Festplatte,
   sortieren, ausführen, Rollen vergleichen, Werte durchprobieren, Flows, was
   Ordner vererben.
4. [Variablen, Umgebungen und Secrets](environments.md) – `{{variablen}}`,
   eingebaute Werte wie Zeit und UUID, welcher Wert gilt, Umgebungen, verschlüsselte Secrets im Team.
5. [Secrets einfach erklärt](secrets.md) – öffentliche und private Schlüssel,
   Schritt für Schritt.
6. [Skripte und Tests](../scripting.md) – TypeScript vor dem Request und nach
   der Response, Tests, Skripte aus Postman und Bruno.
7. [Import und Export](import-export.md) – Postman (auch Export), Insomnia, HAR,
   Bruno, OpenAPI, WSDL (SOAP), cURL.
8. [Verlauf](history.md) – jeder Request, den du gesendet hast.
9. [Tastenkürzel](shortcuts.md)
10. [Einstellungen](settings.md) – Sprache, Proxy, zusätzliche CA-Zertifikate,
    Client-Zertifikate, neue Versionen.
11. [Kommandozeile](../cli.md) – Collections in der CI ausführen.

Zum Nachschlagen: [Dateiformat der Collections](../../format/v1.md) (Englisch).

## Sprache und Farben

Die Oberfläche gibt es auf Deutsch und Englisch. Die App richtet sich nach der
Sprache des Betriebssystems, solange du in den [Einstellungen](settings.md) keine
andere wählst. Dasselbe gilt für das helle und das dunkle Design.

<!-- {% endraw %} -->
