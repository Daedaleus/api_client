# Verlauf

[English](../../manual/history.md)

Jeder Request, den du sendest, wird mit seiner Antwort festgehalten (oder mit dem
Grund, warum es keine gab). Öffne dazu **Verlauf** in der Navigation links.

- Die Einträge sind nach Tagen gruppiert, die neuesten zuerst. Das Filterfeld
  sucht nach Methode, URL, Status oder Collection.
- Ein Klick auf einen Eintrag öffnet ihn als neuen, nicht gespeicherten Tab, mit
  dem Request, wie er gesendet wurde, und seiner Antwort.
- *Verlauf leeren* (Papierkorb) löscht nach einer Rückfrage alle Einträge.

**Datenschutz:** Der Verlauf liegt nur auf deinem Rechner, im Datenordner der App,
nie in einer Collection. Er landet also nicht im Git. Werte von Secrets werden
durch `•••` ersetzt, Zugangsdaten (`Authorization`, `Cookie`, API-Keys) nie
festgehalten. Behalten werden die neuesten 200 Requests und Bodys bis je 64 KB.

Requests der [Kommandozeile](../cli.md) werden nicht festgehalten.
