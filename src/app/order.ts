/** La lista con el de `from` movido a `to`; los demás conservan su orden. Más allá del final va al último lugar;
 *  fuera de la lista o en su mismo lugar devuelve la misma lista, para no guardar nada. */
export function moved<T>(list: T[], from: number, to: number): T[] {
  to = Math.min(to, list.length - 1);
  if (from === to || from < 0 || to < 0 || from >= list.length) return list;
  const out = [...list];
  out.splice(to, 0, ...out.splice(from, 1));
  return out;
}
