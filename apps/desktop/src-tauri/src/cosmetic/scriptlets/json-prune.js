function bytwina_json_prune(keys) {
  var names = String(keys === undefined || keys === null ? '' : keys).split(' ').filter(Boolean);
  if (names.length === 0) { return; }
  try {
    if (typeof JSON.parse !== 'function' || JSON.parse.__bytwina) { return; }
    var prune = function (node, depth) {
      if (node === null || typeof node !== 'object' || depth > 8) { return; }
      if (Object.prototype.toString.call(node) === '[object Array]') {
        for (var i = 0; i < node.length; i += 1) { prune(node[i], depth + 1); }
        return;
      }
      for (var j = 0; j < names.length; j += 1) {
        if (Object.prototype.hasOwnProperty.call(node, names[j])) { delete node[names[j]]; }
      }
      var props = Object.keys(node);
      for (var k = 0; k < props.length; k += 1) { prune(node[props[k]], depth + 1); }
    };
    var original = JSON.parse;
    var parse = function (text, reviver) {
      var value = original.call(JSON, text, reviver);
      try { prune(value, 0); } catch (e) {}
      return value;
    };
    parse.__bytwina = true;
    JSON.parse = parse;
  } catch (e) {}
}
