# Visualizer

A post-response script draws a page from the response:

```js
const template = `<table>
  <tr><th>ID</th><th>Name</th></tr>
  {{#each rows}}<tr><td>{{id}}</td><td>{{name}}</td></tr>{{/each}}
</table>`;
pm.visualizer.set(template, { rows: pm.response.json().items });
```

The template is Handlebars. Keep what the script already does: add your part, in its own block when names could clash. Base the page on the response you read, and cope with fields that are missing.

After editing, `send_request` with `rerun` set to the result you read runs the scripts again on that response and sends nothing. The summary says `visualizer: "set"` when the script set a page, `"none"` when it did not; `scriptErrors` tells why.
