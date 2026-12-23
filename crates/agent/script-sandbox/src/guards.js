// Some built-in array methods walk every index up to `length` without checking whether the script
// should stop. An empty array can claim billions of entries, so such receivers are refused. The
// memory limit keeps real arrays below this length, because each entry takes 16 bytes.
(() => {
  const MAX_LENGTH = 2 ** 24;
  const { apply, defineProperty } = Reflect;
  const TooLong = RangeError;

  const check = (value) => {
    if (value?.length > MAX_LENGTH) throw new TooLong(`the array is longer than ${MAX_LENGTH} entries`);
  };

  const guard = (owner, name) => {
    const original = owner[name];
    const guarded = {
      [name](...values) {
        check(this);
        for (let i = 0; i < values.length; i++) check(values[i]);
        return apply(original, this, values);
      },
    }[name];
    defineProperty(guarded, "length", { value: original.length, configurable: true });
    defineProperty(owner, name, { value: guarded, writable: true, configurable: true });
  };

  const names = [
    "concat", "copyWithin", "fill", "flat", "flatMap", "join", "reverse", "shift", "slice", "sort",
    "splice", "toLocaleString", "toReversed", "toSorted", "toSpliced", "toString", "unshift", "with",
  ];
  for (const name of names) guard(Array.prototype, name);
})();
