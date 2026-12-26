// Dựng mẫu ngày giờ từ tùy chọn của script, theo cách của ICU: tìm mẫu có sẵn gần nhất của ngôn ngữ rồi chỉnh.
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

// Ghép tên mẫu từ những phần có mặt, như CLDR: `yMMMd` là năm, tháng bằng chữ, ngày.
function datePattern({ weekday, year, month, day }, { names, dates }, gap) {
  if (!names && (weekday || isWord(month))) gap('Tên thứ và tên tháng của ngôn ngữ này');
  const has = (year ? 'y' : '') + (month ? (isWord(month) ? 'MMM' : 'M') : '') + (day ? 'd' : '');
  const asked = { y: year === '2-digit' ? 2 : 1, M: month === '2-digit' ? 2 : 1, d: day === '2-digit' ? 2 : 1 };
  const [base, sizes] = closest(has, asked, month === 'long', Boolean(weekday), dates);
  if (has && !base) gap('Năm và ngày mà không có tháng');
  if (weekday && has && !day) gap('Thứ đi cùng tháng hay năm mà không có ngày');
  const isShortest = weekday !== 'long' && month !== 'long';
  const full = !weekday ? base : !has ? 'E' : ((isShortest ? dates[`E${has}`] : undefined) ?? joinWeekday(has, base, dates));
  return full.replace(/'[^']*'|([yMLdE])\1*/g, (found, letter) => {
    if (letter === undefined) return found;
    if (letter === 'E') return { long: 'EEEE', short: 'EEE', narrow: 'EEEEE' }[weekday];
    if (found.length >= 3) return letter.repeat({ long: 4, narrow: 5 }[month] ?? 3);
    return asked[letter] === (sizes[letter] ?? 1) ? found : letter.repeat(asked[letter]);
  });
}

// Chọn mẫu có độ rộng gần với cái được xin nhất, như ICU: phần nào khác với độ rộng mà mẫu ứng với thì mới viết lại
// theo ý script. Nhờ vậy xin tháng `numeric` ở en-GB vẫn ra 07.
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
  // Tiếng Nhật đếm giờ buổi chiều từ 0, nhưng chỉ khi có cả giây.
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

// Giờ 24 viết một hay hai chữ số khi script chỉ xin `numeric`.
function isLongHour(minute, second, isPadded, { is12Hour, isHourShort, hour = 'HH' }) {
  if (is12Hour) return true;
  if (!minute) return hour.startsWith('HH');
  const wide = [minute, second].filter((width) => width === '2-digit').length;
  if (!isPadded && wide === (second ? 2 : 1)) return false;
  return !isHourShort || (hour.startsWith('HH') && Boolean(second || isPadded));
}

module.exports = { NAMES, cycleOf, join, datePattern, timePattern };
