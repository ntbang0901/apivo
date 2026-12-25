// Những lớp mà script lấy bằng require('postman-collection').
const { PropertyBase, PostmanProperty, PostmanPropertyDescription } = require('#sdk/property');
const { PostmanPropertyList } = require('#sdk/list');
const { PostmanHeader, PostmanHeaderList } = require('#sdk/header');
const { PostmanVariable, PostmanVariableList } = require('#sdk/variable');
const { PostmanVariableScope } = require('#sdk/scope');
const { PostmanUrl, PostmanQueryParam } = require('#sdk/url');
const { PostmanFormParam, PostmanRequestBody } = require('#sdk/body');
const { PostmanRequestAuth } = require('#sdk/auth');
const { PostmanRequest } = require('#sdk/request');
const { PostmanResponse } = require('#sdk/response');
const { PostmanCookie, PostmanCookieList } = require('#sdk/cookie');
const collection = require('#sdk/collection');

module.exports = {
  PropertyBase,
  Property: PostmanProperty,
  PropertyList: PostmanPropertyList,
  Description: PostmanPropertyDescription,
  Collection: collection.PostmanCollection,
  Item: collection.PostmanItem,
  ItemGroup: collection.PostmanItemGroup,
  Event: collection.PostmanEvent,
  EventList: collection.PostmanEventList,
  Script: collection.PostmanScript,
  Version: collection.PostmanPropertyVersion,
  Cookie: PostmanCookie,
  CookieList: PostmanCookieList,
  FormParam: PostmanFormParam,
  Header: PostmanHeader,
  HeaderList: PostmanHeaderList,
  QueryParam: PostmanQueryParam,
  Request: PostmanRequest,
  RequestAuth: PostmanRequestAuth,
  RequestBody: PostmanRequestBody,
  Response: PostmanResponse,
  Url: PostmanUrl,
  Variable: PostmanVariable,
  VariableList: PostmanVariableList,
  VariableScope: PostmanVariableScope,
};
