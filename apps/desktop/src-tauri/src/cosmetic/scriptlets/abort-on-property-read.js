function bytwina_abort_on_property_read(name) {
  try {
    if (!name) { return; }
    var path = String(name).split('.');
    var prop = path.pop();
    var owner = window;
    for (var i = 0; i < path.length; i += 1) {
      owner = owner[path[i]];
      if (owner === null || owner === undefined) { return; }
    }
    Object.defineProperty(owner, prop, {
      get: function () { throw new ReferenceError('bytwina-aopr'); },
      set: function () {},
      enumerable: false,
      configurable: true
    });
  } catch (e) {}
}
