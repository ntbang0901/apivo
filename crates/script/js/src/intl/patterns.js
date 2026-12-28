// Builds date and time patterns from a script's options as ICU does: find the closest ready pattern of the locale, then adjust.
const NAMES = ['long', 'short', 'narrow'];
const isWord = (month) => NAMES.includes(month);

function cycleOf({ hour12, hourCycle }, { is12Hour = false }) {
  if (hour12 !== undefined) return hour12 ? 'h12' : 'h23';
  return hourCycle ?? (is12Hour ? 'h12' : 'h23');
}

function join(date, time, kind, { joins, isTimeFirst, beforeTime = '' }) {
  if (!date || !time) return date || time;
  const between = `'${joins[kind] ?? joins.usual}'`;
  if (isTimeFirst) return `${kind === 'long' ? `'${beforeTime}'` : ''}${time}${between}${date}`;
  return date + between + time;
}

// Assembles the pattern name from the parts present, as CLDR does: `yMMMd` is year, month as text, day.
function datePattern({ weekday, year, month, day }, { names, dates }, gap) {
  if (!names && (weekday || isWord(month))) gap('weekday and month names for this locale');
  const has = (year ? 'y' : '') + (month ? (isWord(month) ? 'MMM' : 'M') : '') + (day ? 'd' : '');
  const asked = { y: year === '2-digit' ? 2 : 1, M: month === '2-digit' ? 2 : 1, d: day === '2-digit' ? 2 : 1 };
  const [base, sizes] = closest(has, asked, month === 'long', Boolean(weekday), dates);
  if (has && !base) gap('a year and day without a month');
  if (weekday && has && !day) gap('a weekday with a month or year but no day');
  const isShortest = weekday !== 'long' && month !== 'long';
  const full = !weekday ? base : !has ? 'E' : ((isShortest ? dates[`E${has}`] : undefined) ?? joinWeekday(has, base, dates));
  return full.replace(/'[^']*'|([yMLdE])\1*/g, (found, letter) => {
    if (letter === undefined) return found;
    if (letter === 'E') return { long: 'EEEE', short: 'EEE', narrow: 'EEEEE' }[weekday];
    if (found.length >= 3) return letter.repeat({ long: 4, narrow: 5 }[month] ?? 3);
    return asked[letter] === (sizes[letter] ?? 1) ? found : letter.repeat(asked[letter]);
  });
}

// Picks the pattern whose widths are closest to what was asked, as ICU does: only a part differing from the width the
// pattern stands for is rewritten as the script wants. So asking for a `numeric` month in en-GB still gives 07.
function closest(has, asked, isLongMonth, hasWeekday, dates) {
  if (has.includes('MMM')) return [(isLongMonth && dates[`${has}M`]) || dates[has] || (has === 'MMM' ? 'LLL' : ''), { d: 1 }];
  const own = hasWeekday ? [] : Object.keys(dates).filter((key) => key !== has && !/E|MMM/.test(key) && lettersOf(key) === has && key !== 'medium');
  const styles = hasWeekday ? [] : [dates.medium, dates.short].filter((pattern) => pattern && lettersOf(pattern) === lettersOf(dates[has] ?? ''));
  const choices = [...styles.map((pattern) => [pattern, sizesOf(pattern)]), ...own.map((key) => [dates[key], sizesOf(key)]), [dates[has] ?? (has.length === 1 ? has : ''), {}]];
  const distance = (sizes) => [...has].reduce((sum, letter) => sum + Math.abs(asked[letter] - (sizes[letter] ?? 1)), 0);
  return choices.reduce((best, choice) => (distance(choice[1]) < distance(best[1]) ? choice : best));
}

const sizesOf = (pattern) => Object.fromEntries([...pattern.matchAll(/([yMd])\1*/g)].map(([run, letter]) => [letter, run.length]));
const lettersOf = (pattern) => ['y', 'M', 'd'].filter((letter) => pattern.includes(letter)).join('');

function joinWeekday(has, base, dates) {
  if (has === 'd') return dates.Ed;
  return dates[has === 'Md' ? 'EMd' : has === 'MMMd' ? 'EMMMd' : ''] ?? `E, ${base}`;
}

function timePattern({ hour, minute, second, fractionalSecondDigits, timeZoneName, isPadded, ...rest }, data) {
  const cycle = cycleOf(rest, data);
  const is12 = cycle === 'h12' || cycle === 'h11';
  // Japanese counts afternoon hours from 0, but only with seconds.
  const letter = data.isNoonFirst && is12 && second ? 'K' : { h11: 'K', h12: 'h', h23: 'H', h24: 'k' }[cycle];
  const isLong = hour === '2-digit' || (!is12 && isLongHour(minute, second, isPadded || Boolean(timeZoneName && !second), data) && !(second && !data.is12Hour && ['short', 'long'].includes(timeZoneName)));
  const hours = hour && letter.repeat(isLong ? 2 : 1);
  const seconds = second && (minute ? 'ss' : 's') + (fractionalSecondDigits ? `'${data.decimal ?? '.'}'${'S'.repeat(fractionalSecondDigits)}` : '');
  const clock = [hours, minute && (hour || second ? 'mm' : 'm'), seconds].filter(Boolean).join(':') || 'S'.repeat(fractionalSecondDigits);
  const isBare = hour && !minute && !second;
  let text = isBare && !is12 && data.hour ? data.hour.replace(/H+/, () => hours) : clock;
  if (hour && is12) text = data.isNoonFirst ? `a${isBare ? data.hour.replace(/H+/, () => hours) : text}` : `${text} a`;
  return timeZoneName ? `${text} z` : text;
}

// Whether a 24 hour is written with one or two digits when the script only asks for `numeric`.
function isLongHour(minute, second, isPadded, { is12Hour, isHourShort, hour = 'HH' }) {
  if (is12Hour) return true;
  if (!minute) return hour.startsWith('HH');
  const wide = [minute, second].filter((width) => width === '2-digit').length;
  if (!isPadded && wide === (second ? 2 : 1)) return false;
  return !isHourShort || (hour.startsWith('HH') && Boolean(second || isPadded));
}

module.exports = { NAMES, cycleOf, join, datePattern, timePattern };
