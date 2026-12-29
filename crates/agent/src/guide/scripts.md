# Scripts

`scripts.beforeRequest` runs before sending, `scripts.afterResponse` after. JavaScript with the `pm` object.

```js
pm.test('status is 200', () => pm.response.to.have.status(200));
pm.test('has an id', () => pm.expect(pm.response.json().id).to.be.a('string'));
pm.environment.set('orderId', pm.response.json().id);
```

A script you write is not reviewed yet: it sees `•••` instead of secret variables and cookie values, cannot read the vault, change cookies or query datasets, cannot send the request with another method or to another address than the one asked about, and may only send to addresses the user already uses. The user reviews it in the app. Do not try to work around this.

Test for real behaviour (fields, types, values), not only the status code.
