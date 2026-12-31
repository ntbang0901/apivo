export const OLD = `openapi: 3.0.3
info: { title: Shop }
servers: [{ url: 'https://shop.test' }]
paths:
  /pets:
    get:
      summary: List pets
      operationId: listPets
      parameters: [{ name: limit, in: query, schema: { type: integer, example: 10 } }]
      responses: { '200': { description: ok } }
    post:
      summary: Add a pet
      operationId: addPet
      requestBody:
        content:
          application/json:
            schema: { type: object, properties: { name: { type: string, example: Tom } } }
      responses: { '201': { description: ok } }
  /pets/{petId}:
    get:
      summary: Read a pet
      operationId: getPet
      parameters: [{ name: petId, in: path, required: true, schema: { type: string } }]
      responses: { '200': { description: ok } }
  /old:
    get: { summary: Old thing, operationId: old, responses: { '200': { description: ok } } }
`;

export const NEW = OLD.replace(
  'example: 10 } }]',
  'example: 10 } }, { name: sort, in: query, schema: { type: string, example: name } }]',
)
  .replace('example: Tom } } }', 'example: Tom }, age: { type: integer, example: 3 } } }')
  .replace('{petId}', '{id}')
  .replace('name: petId', 'name: id')
  .replace(
    "  /old:\n    get: { summary: Old thing, operationId: old, responses: { '200': { description: ok } } }\n",
    "  /owners:\n    get: { summary: List owners, operationId: listOwners, responses: { '200': { description: ok } } }\n",
  );
