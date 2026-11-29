function bytwina_no_setinterval_if(needle) {
  try {
    if (typeof window.setInterval !== 'function' || window.setInterval.__bytwina) { return; }
    var text = needle === undefined || needle === null ? '' : String(needle);
    if (text === '') { return; }
    var original = window.setInterval;
    var wrapped = function (handler) {
      var source = typeof handler === 'string' ? handler : (handler && handler.toString ? handler.toString() : '');
      if (source.indexOf(text) !== -1) { return 0; }
      return original.apply(window, arguments);
    };
    wrapped.__bytwina = true;
    window.setInterval = wrapped;
  } catch (e) {}
}
