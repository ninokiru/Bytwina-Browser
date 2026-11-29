function bytwina_window_open_defuser(pattern) {
  try {
    if (typeof window.open !== 'function' || window.open.__bytwina) { return; }
    var needle = pattern === undefined || pattern === null ? '' : String(pattern);
    var original = window.open;
    var wrapped = function (url) {
      var target = url === undefined || url === null ? '' : String(url);
      if (needle === '' || target.indexOf(needle) !== -1) { return null; }
      return original.apply(window, arguments);
    };
    wrapped.__bytwina = true;
    window.open = wrapped;
  } catch (e) {}
}
