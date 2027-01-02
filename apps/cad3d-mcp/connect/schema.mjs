// Holds a value to a JSON Schema, as far as the schemas beside this file go: a file handed over is
// checked where nothing can be installed. A keyword that is not known here is an error, so that a
// schema cannot ask for something that is then left out in silence.

const KNOWN = new Set(['$schema', '$id', '$defs', '$ref', 'title', 'description', 'type', 'const', 'enum', 'pattern', 'minLength', 'minimum', 'minItems', 'items', 'required', 'properties', 'additionalProperties', 'minProperties']);

const typeOf = (v) => (v === null ? 'null' : Array.isArray(v) ? 'array' : Number.isInteger(v) ? 'integer' : typeof v);

/** Every place where `value` is not as `schema` has it, one line each. */
export function violations(schema, value, root = schema, at = '$') {
  for (const k of Object.keys(schema)) if (!KNOWN.has(k)) throw new Error(`the schema asks for ${k}, which is not checked here`);
  if (schema.$ref) {
    const to = schema.$ref.replace(/^#\//, '').split('/').reduce((o, k) => o?.[k], root);
    if (!to) throw new Error(`${schema.$ref} leads nowhere`);
    return violations(to, value, root, at);
  }
  const type = typeOf(value);
  const types = [schema.type ?? []].flat();
  if (types.length && !types.includes(type) && !(type === 'integer' && types.includes('number'))) return [`${at} is ${type}, not ${types.join(' or ')}`];
  const wrong = [];
  if ('const' in schema && value !== schema.const) wrong.push(`${at} is not ${JSON.stringify(schema.const)}`);
  if (schema.enum && !schema.enum.includes(value)) wrong.push(`${at} is none of ${schema.enum.join(', ')}`);
  if (type === 'string') {
    if (schema.pattern && !new RegExp(schema.pattern, 'u').test(value)) wrong.push(`${at} does not match ${schema.pattern}`);
    if (schema.minLength && value.length < schema.minLength) wrong.push(`${at} is too short`);
  }
  if ('minimum' in schema && typeof value === 'number' && value < schema.minimum) wrong.push(`${at} is below ${schema.minimum}`);
  if (type === 'array') {
    if (value.length < (schema.minItems ?? 0)) wrong.push(`${at} has ${value.length} items`);
    if (schema.items) value.forEach((v, k) => wrong.push(...violations(schema.items, v, root, `${at}[${k}]`)));
  }
  if (type === 'object') {
    for (const k of schema.required ?? []) if (!Object.hasOwn(value, k)) wrong.push(`${at}.${k} is missing`);
    if (Object.keys(value).length < (schema.minProperties ?? 0)) wrong.push(`${at} is empty`);
    for (const [k, v] of Object.entries(value)) {
      const known = Object.hasOwn(schema.properties ?? {}, k) ? schema.properties[k] : schema.additionalProperties;
      if (known === false) wrong.push(`${at}.${k} is not known`);
      else if (known && known !== true) wrong.push(...violations(known, v, root, `${at}.${k}`));
    }
  }
  return wrong;
}
