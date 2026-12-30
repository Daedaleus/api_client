# Secrets einfach erklärt

[English](../../manual/secrets.md)

So bewahrst du Passwörter, Tokens und API-Keys in einer Collection auf, die im Git
liegt, ohne dass jemand sie lesen kann, der es nicht soll. Vorwissen über
Verschlüsselung brauchst du nicht.

## Kurz gesagt

1. Setz bei einer Variable den Haken **Secret**. Ab dann wird ihr Wert
   verschlüsselt gespeichert.
2. Committe die Collection wie gewohnt, auch den Ordner `secrets`.
3. Wer die Secrets lesen soll, schickt dir einmal den eigenen **öffentlichen
   Schlüssel**; du trägst ihn unter *Empfänger der Secrets* ein.

Ihr müsst kein gemeinsames Passwort ausmachen, und es gibt keinen Server, der
etwas speichert.

## Die Idee: ein Vorhängeschloss und sein Schlüssel

CDog verschlüsselt mit [age](https://age-encryption.org/), einem kleinen,
quelloffenen Werkzeug genau dafür. (Installieren musst du es nicht, es ist in die
App eingebaut.) Jeder hat ein Schlüsselpaar. Die App legt es an, wenn du dein
erstes Secret speicherst:

| | Öffentlicher Schlüssel | Privater Schlüssel |
|---|---|---|
| Stell dir vor | ein offenes Vorhängeschloss | den Schlüssel dazu |
| Er kann | abschließen (verschlüsseln) | aufschließen (entschlüsseln) |
| Sieht so aus | `age1qyq…` | `AGE-SECRET-KEY-1…` |
| Wer darf ihn haben | alle – per Mail, im Chat, im Git | **nur du** |
| Wo liegt er | in `.age-recipients` in der Collection | im Konfigurationsordner der App auf deinem Rechner |

Ein Secret wird mit den Schlössern aller Empfänger zugleich abgeschlossen, und
jeder ihrer Schlüssel öffnet es. Wer nur die Dateien aus dem Git hat, hat zwar die
Schlösser, aber keinen Schlüssel, und sieht nur Zeichensalat.

## Secrets mit jemandem teilen

Angenommen, Anna hat eine Collection mit Secrets, und Ben soll sie benutzen.

1. **Ben** öffnet die Collection, dann *Umgebung* → *Empfänger ändern …*, und
   kopiert *Dein öffentlicher Schlüssel*. Er schickt ihn Anna, das darf eine
   normale Chat-Nachricht sein.
2. **Anna** öffnet denselben Dialog, fügt Bens Schlüssel hinzu und speichert. Die
   App verschlüsselt alle Secrets der Collection neu, jetzt für beide.
3. **Anna** committet und pusht `.age-recipients` und den Ordner `secrets`.
4. **Ben** pullt und kann Requests mit den Secrets senden.

Selbst eintragen kann Ben sich nicht: Nur wer die Secrets lesen kann, kann sie für
andere verschlüsseln.

## Secrets in der CI

Eine Pipeline ist wie ein weiteres Teammitglied: Sie bekommt ein eigenes
Schlüsselpaar.

1. Erzeuge es mit dem Programm age: `age-keygen -o ci-key.txt`. In der Datei stehen
   der private Schlüssel und als Kommentar der öffentliche.
2. Trag den öffentlichen Schlüssel als Empfänger ein und committe, wie oben.
3. Leg den Inhalt von `ci-key.txt` als geschützte Variable in deinem CI-System ab
   und gib ihn der Kommandozeile als `API_CLIENT_IDENTITY` mit. Lösch danach die
   Datei.

Mehr dazu unter [Kommandozeile](../cli.md).

## Gut zu wissen

- **Sichere deinen privaten Schlüssel.** Er steht in der Datei `identity.txt` im
  Konfigurationsordner der App. Ist er weg, kann ihn niemand wiederherstellen;
  dann muss ein anderer Empfänger deinen neuen Schlüssel eintragen. Warst du der
  einzige, sind die Werte verloren, und du musst sie neu eingeben.
- **Verlässt jemand das Team,** entferne den Schlüssel *und* ändere die Passwörter
  und Tokens selbst. Was die Person einmal lesen konnte, steht weiter in der
  Git-Historie, verschlüsselt für ihren Schlüssel.
- **War ein Secret zuerst eine normale Variable** und wurde so committet, steht es
  in der Git-Historie. Der Haken *Secret* entfernt es dort nicht mehr: Ändere das
  Passwort.
- **SSH-Schlüssel gehen auch:** `ssh-ed25519 …` oder `ssh-rsa …` kann Empfänger
  sein. Die App benutzt unverschlüsselte Schlüssel aus `~/.ssh`.
- **Und SOPS?** SOPS ist ein Werkzeug, das Werte in Konfigurationsdateien
  verschlüsselt, oft ebenfalls mit age. CDog braucht es nicht und kann
  SOPS-Dateien nicht lesen. Denselben age-Schlüssel kannst du aber für beides
  verwenden.

Wo du Secrets überall einsetzen kannst, steht unter
[Variablen, Umgebungen und Secrets](environments.md#secrets).
