function bytwina_set_constant(name, raw) {
  try {
    if (!name) { return; }
    var path = String(name).split('.');
    var prop = path.pop();
    var owner = window;
    for (var i = 0; i < path.length; i += 1) {
      owner = owner[path[i]];
      if (owner === null || owner === undefined) { return; }
    }
    var value = raw;
    if (raw === 'true') { value = true; }
    else if (raw === 'false') { value = false; }
    else if (raw === 'null') { value = null; }
    else if (raw === 'undefined') { value = undefined; }
    else if (raw === 'noopFunc') { value = function () {}; }
    else if (raw === 'emptyArr') { value = []; }
    else if (raw === 'emptyObj') { value = {}; }
    // configurable: true để trang tự defineProperty lại không ném TypeError
    // (làm hỏng script của trang), đổi lại trang có thể xoá thuộc tính này.
    Object.defineProperty(owner, prop, {
      get: function () { return value; },
      set: function () {},
      enumerable: false,
      configurable: true
    });
  } catch (e) {}
}
