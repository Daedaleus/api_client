# Skripte und Tests

[English](../scripting.md)

<!-- {% raw %} -->

Jeder Request kann zwei Skripte haben, in TypeScript oder einfachem JavaScript:

- **Vor dem Request** – läuft, bevor `{{variablen}}` ausgefüllt werden. Es kann Methode, URL,
  Header und einen JSON- oder Text-Body ändern und Variablen setzen.
- **Nach der Response** – läuft, sobald die Antwort da ist. Es kann die Antwort lesen und
  Variablen setzen, z. B. ein Token für die folgenden Requests.

Du bearbeitest sie im Bereich *Skripte* des Requests; gespeichert werden sie in seiner Datei
([Format](../format/v1.md#scripts), Englisch). Was sie protokollieren, steht im Tab *Log* der
Antwort.

Die Collection und jeder Ordner können dieselben zwei Skripte haben (Klick im Baum, Bereich
*Skripte*), z. B. eine Anmeldung oder einen gemeinsamen Header für alle Requests darin. Vor dem
Senden laufen sie von außen nach innen: Collection, äußere Ordner, innere Ordner, dann das des
Requests; nach der Response umgekehrt. Jedes sieht, was die vorigen geändert und gesetzt haben.
Scheitert eines, stoppt es die übrigen, und die Meldung nennt Ordner oder Collection. Auch die
Kommandozeile führt sie aus.

```ts
// Vor dem Request
req.setHeader('X-Request-Id', String(Date.now()));
if (!env.has('token')) log('noch kein Token – erst anmelden');

// Nach der Response
const body = res.json<{ token: string }>();
env.set('token', body.token);
log('angemeldet, Status', res.status);
```

## API

Die vollständige API mit allen Typen steht in
[`shared-api.d.ts`](https://github.com/Daedaleus/api_client/blob/main/crates/cdog_scripting/api/shared-api.d.ts)
und
[`script-api.d.ts`](https://github.com/Daedaleus/api_client/blob/main/crates/cdog_scripting/api/script-api.d.ts).

| Name | Was |
|---|---|
| `req` | Der Request: `method`, `url`, `body` (JSON oder Text, sonst `null`), `getHeader`, `setHeader`, `removeHeader`, `headers()`. Vor dem Senden wirken Änderungen; danach ist es der Request, wie er gesendet wurde. |
| `res` | Die Antwort (erst danach): `status`, `timeMs`, `getHeader`, `headers()`, `text()`, `json()`, `xml()` ([XML](#xml-und-soap)). |
| `env` | Variablen: `get` und `has` sehen jede Variable, die für den Request gilt; `set` setzt eine. |
| `cdog` | Zeit und Zufallswerte wie bei [`{{$now}}`](manual/environments.md#dynamische-werte): `now('+2h utc')`, `today("-1d 'dd.MM.yyyy'")`, `uuid()`, `randomInt(1, 6)`, `randomString(8)`, `randomEmail()`. |
| `log(...)` / `console.log(...)` | Eine Zeile im Log; Werte, die kein Text sind, als JSON. |
| `test(name, check)` | Ein benannter Test, siehe unten. |
| `expect(value)` | Prüfungen in einem Test, z. B. `expect(res.status).toBe(200)`. |

**Mit `env.set` gesetzte Variablen** sind die stärksten von allen, stärker als die des Requests.
Sie gelten für diesen und die folgenden Requests der Collection, bis sie geschlossen wird. Sie
bleiben nur im Arbeitsspeicher und werden nie gespeichert; ein Token, das ein Skript ablegt,
kann also nicht im Git landen.

## XML und SOAP

`res.xml()` liest eine XML-Antwort und gibt ihr oberstes Element zurück:

```ts
const order = res.xml().find('/Envelope/Body/PlaceOrderResponse');
test('hat einen Preis', () => expect(order?.find('price')?.text).toBe('4.20'));
env.set('orderId', order?.attribute('id') ?? '');
log(res.xml().findAll('//item').length, 'items');
```

- Ein Element hat `name`, `text`, `children`, `attribute(name)`, `find(pfad)` und
  `findAll(pfad)`. Werte sind immer Text; zum Rechnen nimmst du `Number(…)`.
- Pfade lassen das Namespace-Präfix weg: `Body` findet `soap:Body`. Sie beginnen beim
  Element oder mit einem Schrägstrich ganz oben im Dokument (`/Envelope/Body`).
  `//item` findet es überall, `item[2]` ist das zweite, `*` ein beliebiges.
- Der Editor schlägt in `find('…')`, `findAll('…')` und `attribute('…')` die Pfade und
  Attribute der letzten Antwort oder der gespeicherten Beispiele vor, in einem Flow die
  aus dem letzten Lauf.
- XML mit einem Dokumenttyp (`<!DOCTYPE …>`) wird nicht gelesen.

## Tests

```ts
test('Status ist 200', () => {
  expect(res.status).toBe(200);
});

test('liefert das Produkt', () => {
  const product = res.json();
  expect(product).toHaveProperty('id', 42);
  expect(product.tags).toContain('tea');
  expect(res.getHeader('content-type')).toMatch(/json/);
});
```

Ein gescheitertes `expect` lässt nur seinen Test scheitern, das Skript läuft weiter. Die
Ergebnisse stehen im Tab *Tests* der Antwort (bestanden von allen, mit dem Grund für jeden
Fehlschlag). Tests dürfen `async` sein. Ein `expect` außerhalb eines Tests lässt das ganze Skript
scheitern.

Prüfungen: `toBe`, `toEqual` (tief), `toBeTruthy`, `toBeFalsy`, `toBeDefined`, `toBeUndefined`,
`toBeNull`, `toBeGreaterThan`, `toBeGreaterThanOrEqual`, `toBeLessThan`, `toBeLessThanOrEqual`,
`toContain`, `toMatch`, `toHaveLength`, `toHaveProperty`; jede lässt sich mit `.not` umkehren
(`expect(res.status).not.toBe(500)`).

Auch die [Kommandozeile](cli.md) führt die Tests aus: Ein Request besteht nur, wenn alle seine
Tests bestehen, und der JUnit-Bericht nennt jeden Test.

## Skripte aus Postman und Bruno

Importierte Collections behalten ihre Skripte unverändert: Postmans Pre-request- und
Test-Skripte (und die von Insomnia) werden zu den Skripten vor dem Request und nach der
Response, Brunos `script:pre-request`, `script:post-response` und `tests` ebenso. Brunos
`assert`-Block wird zu Tests (`res.status: eq 200` →
`test(…, () => expect(res.getStatus()).to.eql(200))`); Prüfungen ohne Gegenstück stehen nach dem
Import in der Liste.

Damit diese Skripte unverändert laufen, bietet die API auch den üblichen Teil beider Programme
([`compat.d.ts`](https://github.com/Daedaleus/api_client/blob/main/crates/cdog_scripting/api/compat.d.ts)):

- **Prüfungen im Chai-Stil** – `expect(x).to.equal(1)`, `.to.be.above(2)`,
  `.to.have.property('id')`, `.to.include('a')`, `.to.be.a('string')`, `.not`, `.deep` und mehr;
  auch `pm.expect`.
- **Postman** – `pm.test`, `pm.expect`, `pm.response` (`code`, `json()`, `text()`,
  `responseTime`, `headers.get()`, `to.have.status(200)`, `to.have.header(…)`, `to.be.ok`),
  `pm.request` (Methode, URL, Header, Body), `pm.environment` / `pm.variables` /
  `pm.collectionVariables` / `pm.globals` (`get`, `set`, `unset`, `has`, `replaceIn`).
- **Insomnia** – `insomnia` ist dasselbe Objekt wie `pm` (`insomnia.test`, `insomnia.expect`,
  `insomnia.response` …).
- **Bruno** – `bru.getEnvVar` / `setEnvVar` / `getVar` / `setVar` / `interpolate`,
  `req.getUrl()` / `setUrl()` / `getMethod()` / `setBody()` …, `res.getStatus()` / `getBody()` /
  `getHeader()` / `getResponseTime()` und `res.body`.

Alle Variablenbereiche von Postman und Bruno sind hier die Skript-Variablen (`env`): Was ein
Skript setzt, gilt für die folgenden Requests der Collection und wird nie gespeichert. Weitere
Requests aus einem Skript senden (`pm.sendRequest`, `bru.sendRequest`), die Reihenfolge ändern
(`setNextRequest`) und warten (`bru.sleep`) gehen nicht und stoppen das Skript mit einer klaren
Meldung.

## Grenzen

Skripte laufen abgeschottet ([ADR S1](../adr/s1-script-runtime.md), Englisch): eine frische
JavaScript-Engine (QuickJS) pro Lauf, gestoppt nach **5 Sekunden** oder **64 MB** Speicher. Es gibt
nur die API oben, also kein `fetch`, keine Timer, Dateien, kein `require` und keine Node.js-Module,
kein `Intl`.

Ein gescheitertes Skript stoppt, was danach kommt: Scheitert eines **vor** dem Request, wird er
nicht gesendet; scheitert eines **nach** der Response, bleibt sie sichtbar, mit der Meldung
darüber. Für die Kommandozeile zählt ein gescheitertes Skript nach der Response als
fehlgeschlagener Request.

TypeScript-Typen werden vor dem Lauf entfernt, nicht geprüft. Syntaxfehler und Fehler beim Laufen
nennen die Zeile des Skripts, wie du es geschrieben hast, z. B.
`TypeError: cannot read property 'length' of undefined (line 9)`. Der Editor prüft die Typen und
ergänzt die API beim Tippen ([ADR S2](../adr/s2-script-assist.md), Englisch).

## Flows

Ein Flow testet mehrere Requests zusammen, z. B. anmelden, eine Bestellung anlegen und wieder
löschen. Er ist eine Datei im Ordner `flows` der Collection, z. B. `flows/order.flow.ts`:

```ts
test('legt eine Bestellung an und löscht sie', async () => {
  await step('meldet an', async () => {
    const login = await send('Auth/Login', { variables: { user: 'alice' } });
    env.set('token', login.json<{ token: string }>().token);
  });

  const order = await send('Orders/Create', { body: { item: 1 } });
  expect(order.status).toBe(201);

  env.set('orderId', order.json<{ id: number }>().id);
  expect((await send('Orders/Delete')).status).toBe(204);
});
```

```ts
test.each(dataFile('users.csv'))('meldet $name an', { retries: 1 }, async (user) => {
  const login = await send('Auth/Login', { variables: { user: user.name } });
  expect(login.status).toBe(200);
});
```

- `test(name, run)` fügt einen Test hinzu. Die Tests einer Datei laufen nacheinander; ein
  gescheiterter stoppt den nächsten nicht. Ein Flow braucht mindestens einen.
- `send(path, overrides?)` sendet einen gespeicherten Request der Collection und gibt seine
  Antwort zurück, mit denselben Funktionen wie `res`. Der Pfad nennt Ordner und Request; haben
  mehrere denselben, gilt der erste im Baum. Eigene URLs kann ein Flow nicht senden, nur
  Requests der Collection.
- `overrides` ändern den Request nur für dieses Senden: `variables` (stärker als alle anderen),
  `headers` (ersetzen gleichnamige) und `body` (Text oder ein Wert, der als JSON gesendet wird).
- `test.each(rows)(name, run)` fügt einen Test pro Zeile hinzu und gibt sie an `run`. Im Namen
  steht `$spalte` für einen Wert der Zeile und `%s` für die ganze Zeile.
- `dataFile(name)` liest die Zeilen einer CSV- oder JSON-Datei aus dem Ordner `flows`, im selben
  Format wie die [Datendateien des Runners](cli.md). Pfade in andere Ordner werden abgelehnt.
  Alle Werte sind Text.
- `test(name, { retries: 2 }, run)` wiederholt einen gescheiterten Test, bis zu 10-mal; der letzte
  Versuch entscheidet. Variablen aus einem gescheiterten Versuch bleiben gesetzt.
- `step(name, run)` fasst einen Teil eines Tests in den Ergebnissen unter einem Namen zusammen und
  gibt zurück, was `run` zurückgibt. Schritte lassen sich verschachteln.
- Ein Fehlerstatus wie 404 ist eine normale Antwort, prüfe ihn mit `expect`. `send` wirft einen
  Fehler, wenn es den Request nicht gibt, er sich nicht senden lässt oder eines seiner Skripte
  scheitert.
- Die eigenen Skripte des Requests laufen wie immer. Ihre `test(…)`-Ergebnisse entscheiden nicht,
  ob der Flow besteht.
- `env`, `cdog`, `log`, `console` und `expect` funktionieren wie in Skripten. Mit `env.set` gesetzte
  Variablen gelten auch in den Skripten der Requests und in den folgenden Flows.
- `req`, `res` und die Funktionen aus Postman und Bruno (`pm`, `bru`) gibt es in Flows nicht.
- Eine Flow-Datei darf 5 Minuten dauern und 64 MB Speicher benutzen.

Die genauen Typen stehen in
[`flow-api.d.ts`](https://github.com/Daedaleus/api_client/blob/main/crates/cdog_scripting/api/flow-api.d.ts).
Flows laufen in der App (*Flows* in der Navigation) und auf der [Kommandozeile](cli.md#flows).

<!-- {% endraw %} -->
