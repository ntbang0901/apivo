// domutils 1.x takes quadratic time in the number of matches, so a large page holds a script for minutes: findAll
// copies its result at every element, removeSubsets searches the whole list for every ancestor of every node.
// These give the same lists. Newer releases pick other elements in fragments and across <br>.
const DomUtils = require('../node_modules/domutils/index.js');

DomUtils.findAll = (test, elements) => {
  const found = [];
  const visit = (nodes) => {
    for (const node of nodes) {
      if (!DomUtils.isTag(node)) continue;
      if (test(node)) found.push(node);
      if (node.children.length > 0) visit(node.children);
    }
  };
  visit(elements);
  return found;
};

// Changes the list in place, as callers hold on to it.
DomUtils.removeSubsets = (nodes) => {
  const members = new Set(nodes);
  const known = new Map();
  const isCovered = (node) => {
    const passed = [];
    let at = node;
    while (at && !members.has(at) && !known.has(at)) {
      passed.push(at);
      at = at.parent;
    }
    const answer = Boolean(at) && (members.has(at) || known.get(at));
    for (const one of passed) known.set(one, answer);
    return answer;
  };
  let kept = 0;
  for (const node of members) if (!isCovered(node.parent)) nodes[kept++] = node;
  nodes.length = kept;
  return nodes;
};

module.exports = DomUtils;
