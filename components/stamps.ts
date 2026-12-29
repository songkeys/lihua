// Li Hua's stamps. The same person always writes with the same one, so letters are known by it at a glance.

/** The inks one stamp is printed in: the key, a second and a light one, an accent, and the paper. */
type Inks = readonly [key: string, second: string, wash: string, accent: string, paper: string];

const palettes: Inks[] = [
  ["#103970", "#3178af", "#b8d4dc", "#e9543c", "#fff1cd"],
  ["#07554e", "#248d83", "#b2dbca", "#df8a27", "#fff4d9"],
  ["#5d231c", "#b44734", "#f3b88b", "#e9612e", "#ffebc5"],
  ["#522746", "#a05478", "#e3adc1", "#d78a35", "#fff1de"],
  ["#503819", "#b07a20", "#ebcc80", "#ce4433", "#fff6d8"],
  ["#123e52", "#397e92", "#acd4d8", "#d9553d", "#f5f4de"],
  ["#304521", "#78933f", "#d1d990", "#db6926", "#fff5cf"],
  ["#6c1f34", "#bd4b60", "#ecb6ae", "#e58a34", "#fff1d9"],
  ["#222d60", "#586bb1", "#bbcae8", "#dc6440", "#fff1d9"],
  ["#4d3321", "#9f693e", "#e1bf92", "#c54725", "#fff0d2"],
  ["#412959", "#845ea0", "#cdbae0", "#d8674a", "#fff1da"],
  ["#15462f", "#3e8757", "#a7d2a5", "#d95137", "#fcf2cd"],
];

/** What is on it, drawn from (11, 11) to (109, 98). `hatch` is a fill of fine lines. */
type Picture = { name: string; draw: (inks: Inks, hatch: string) => string };

const pictures: Picture[] = [
  {
    name: "长城",
    draw: ([ink, mid, tint, sun, page], hatch) => `
      <circle cx="77" cy="43" r="20" fill="${sun}"/>
      <path fill="${tint}" d="M8 66l12-9 6 1 13-11 6 5 5-1 9 8 9-5 7 5 9-4 7 1 19-12v83H8Z"/>
      <path fill="${mid}" opacity=".8" d="M8 55q22 9 32 22l16-7 11 2 16-10 10 5 17-9v67H8Z"/>
      <path fill="${page}" d="M10 68q24 11 46 9l48-3-35 9L9 88Z"/>
      <path fill="${mid}" d="M8 88q15-13 21-13 12 0 20 10 11-11 20-13l9-1 8-5 15-1 9 8v59H8Z"/>
      <path fill="${hatch}" d="M10 55q32 14 40 28l-2 19-39 14Z"/>
      <path fill="${ink}" d="M9 95l17-6 10 1 16-8 11-2q7-7 17-9l8-5 9 1 14-6v78H8Z"/>
      <path fill="${page}" d="M85 64q-29 9-28 15t-19 8l-7 5q26-6 28-10c4-5-2-7 29-17Z"/>
      <path fill="${mid}" d="M90 68q-29 12-29 17 0 8-47 19l-5-8 35-6Q60 88 60 81t30-13Z"/>
      <path fill="${ink}" stroke="${page}" stroke-width=".7" d="M80 70l1-11h2v2h3v-2h2v2h2v-2h2l1 9Z"/>
      <path fill="${page}" d="M30 96q39 2 41-4 6 9-16 11l-25 8-7-8Z"/>
      <path fill="${mid}" d="M24 110l11-10q44-1 38-9 13 13-30 22Z"/>
      <path fill="${ink}" stroke="${page}" stroke-width="1.3" d="M17 102l4-21 23-4 11 4 1 19-24 10Z"/>
      <path fill="${mid}" d="M44 80l10 4v14l-10-3Z"/>
      <path fill="${ink}" stroke="${page}" stroke-width="1.3" d="M18 85v-8l5-1v3l4-.5v-3l5-1v3l4-.5v-3l6-1v3l3-1v-3l4 2v3l4 1v-3l5 2v7L45 81Z"/>
      <path fill="${page}" d="M24 91q0-4 3-4t2.5 4v4l-5.5 1ZM34 89q0-4 3-4t2.5 4v4l-5.5 1Z"/>
      <path fill="${ink}" d="M10 108q33 0 58-11t43-7v49H8Z"/>
      <path fill="${hatch}" d="M10 109q33 0 58-11t43-7v49H8Z"/>
      <path fill="${page}" d="M106 83q-40 24-62 25-26 3-25 11h20q-8-5 12-8 27-4 55-28Z"/>
      <path fill="${ink}" d="M13 45q14-3 31 0-16-1-31 0M45 40l44 .5-48 .5Z"/>
      <path d="M44 35q6-1 8 2 3-6 9-6m-9-4q3 0 5 1 1-3 5-3" stroke="${ink}" fill="none" stroke-width="1.3"/>`,
  },
  {
    name: "海港",
    draw: ([ink, mid, tint, sun, page], hatch) => `
      <circle cx="77" cy="48" r="24" fill="${sun}"/>
      <path fill="${tint}" d="M6 53 25 49 37 56 51 55 66 68 78 65 88 67 111 57V120H6Z"/>
      <path fill="${mid}" d="M9 56Q38 63 51 74H9M110 62 89 71 76 74 110 77Z"/>
      <path fill="${mid}" d="M7 78H111V119H7Z"/>
      <path fill="${hatch}" d="M9 76H111V120H9Z"/>
      <g fill="${ink}"><path d="M18 79l7-7 8 2 5-9 6 3 8 6 10 4ZM30 71l4-25h7l4 25Z"/><path d="M31 47h13v3H31Zm1-8 5-5 5 5Zm1 1h8v6h-8Z"/></g>
      <path fill="${page}" d="M33 70l2-19h3v19Zm2-29h3v4h-3Z"/>
      <path fill="${ink}" d="m30 56 16-2-1 4-16 2Zm-1 8 15-2 2 3-20 3Z"/>
      <path fill="${ink}" d="M46 90q40-2 55-6l-7 13H56Z"/>
      <path d="M72 49v39M65 80h25" fill="none" stroke="${ink}" stroke-width="1.6"/>
      <path fill="${page}" stroke="${ink}" stroke-width="1" d="M69 53 51 85 69 82ZM75 58 95 81 75 82Z"/>
      <path fill="${ink}" d="M8 99q20-6 47 0t54 0v29H9Z"/>
      <path stroke="${page}" stroke-width="1.3" d="M9 83h16m8 0h12m35 18h20m-92 7h28m9 0h20m-36-4h25m5 0h7m30-13h14m-92-1h15m-7 3h21"/>
      <path d="M44 35q6-1 8 2 3-6 9-6m-9-4q3 0 5 1 1-3 5-3" stroke="${ink}" fill="none" stroke-width="1.3"/>`,
  },
  {
    name: "狸花",
    draw: ([ink, mid, tint, sun, page], hatch) => `
      <circle cx="64" cy="60" r="38" fill="${sun}"/>
      <path fill="${mid}" d="M7 65l19-13 18 14 34-12 32 15v44H7Z"/>
      <path fill="${page}" d="M10 69h100v23H10Z"/>
      <path fill="${mid}" d="M7 70h103v22H7Z"/>
      <path fill="${hatch}" d="M8 68h103v32H8Z"/>
      <path fill="${ink}" d="M7 104q27-17 48-16l31-7 25 3v52H9Z"/>
      <path fill="${ink}" stroke="${page}" stroke-width="1.4" d="M50 94q-8 0-7-10c0-10 6-14 13-22l2-5-6-6 2-16 7 6q5-2 10 0l6-7 2 17-5 6q4 10 2 23l3 10Z"/>
      <path fill="${mid}" d="M59 41q4 15 4 0m2-1q4 20 4 0m2 1q1 14 4-1M45 78l16-6-12-1m5-7 10 5-6-11m-14 27 13-5-13-1Z"/>
      <path fill="${page}" d="M58 50q5-2 6 0-2 3-6 0m12-1q4-3 6-2-3 4-6 2M63 58q14 0 8 25l-3-7q0-13-5-18Z"/>
      <path stroke="${ink}" stroke-width="8" fill="none" stroke-linecap="round" d="M53 89Q27 96 28 79T18 67"/>
      <path stroke="${tint}" stroke-dasharray="3 5" stroke-width="7" fill="none" d="M53 89Q27 96 28 79T18 67"/>
      <path d="M44 35q6-1 8 2 3-6 9-6m-9-4q3 0 5 1 1-3 5-3" stroke="${ink}" fill="none" stroke-width="1.3"/>`,
  },
  {
    name: "风车",
    draw: ([ink, mid, tint, sun, page], hatch) => `
      <path fill="${tint}" d="M10 50q15 1 20-7 3-8 18-4l6 4h20l6 7h31v36H10Z"/>
      <path fill="${page}" d="M8 55h38v2H8Zm61-11 17-4q7-8 27 4Z"/>
      <path fill="${sun}" d="M7 86Q40 72 73 82t39 3v32H6Z"/>
      <path fill="${mid}" d="M10 82q21 3 41 11t62-11v32H8Z"/>
      <path fill="${hatch}" d="M12 85q19 1 39 13t57-9v26H9Z"/>
      <path fill="${ink}" d="M31 87q6 0 12-5l8-29h20l7 28 5 6Z"/>
      <path fill="${page}" d="M44 85 51 56h9l-4 29Z"/>
      <path fill="${ink}" d="M45 57q3-11 15-15 12 4 15 15Zm5 7h4v5h-5Zm-3 14q3-6 6 0v8h-7Z"/>
      <path fill="${mid}" d="M39 71h41v3H39Zm4-5v5h2v-5Zm33 0v5h2v-5Z"/>
      <g transform="translate(2 4) rotate(30 60 51)" stroke="${ink}" stroke-linejoin="round">
        <path fill="none" stroke="${ink}" stroke-width="2.8" d="M60 14v74M23 51h74"/>
        <path fill="${ink}" d="M60 15H50v25h10Zm0 72h10V62H60ZM24 51v10h25V51Zm72 0V41H71v10Z"/>
        <path fill="none" stroke="${page}" stroke-width="1" d="M55 17v21M65 64v21M27 56h20M73 46h20"/>
        <circle cx="60" cy="51" r="4" fill="${sun}" stroke="${page}" stroke-width="1.6"/>
      </g>
      <path fill="${ink}" d="M7 95q28-3 53 12 9-9 50-17v27H8Z"/>
      <path fill="${page}" d="M68 103l23-7-8 5zm-34-1 13 3-21-1Z"/>`,
  },
  {
    name: "雪山",
    draw: ([ink, mid, tint, , page], hatch) => `
      <path fill="${tint}" d="M8 10h104v72H8Z"/>
      <path fill="${page}" d="M8 41h33l-20 3H8Zm66-10h36v3ZM14 52l20-3 11 3Z"/>
      <path fill="${mid}" d="M6 76 36 50 41 53 66 19 78 39 85 51 91 49 114 82v31H9Z"/>
      <path fill="${page}" d="M6 76 36 50 41 53 66 19 58 48 64 42 56 63 49 57 36 75 40 60 28 70 30 62Z"/>
      <path fill="${page}" d="M66 19 82 45 84 55 74 44 72 49 69 33 63 39ZM85 60l6-11 12 16-12-8Z"/>
      <path fill="${hatch}" d="M67 46l7 10 1-6 17 21-15-6-16 10Z"/>
      <path fill="${page}" d="M8 75q30 10 52 5 38-9 53-3l-12 17-60 7Z"/>
      <path fill="${ink}" d="M8 80q36-1 66 14L112 75v42H8Z"/>
      <path fill="${mid}" d="M11 88q34-2 59 13l34-11-40 19Z"/>
      <path fill="${page}" d="M66 89q20 0 44-16v6Z"/>
      <path fill="${ink}" d="M21 99l12-18h-7l9-14h-4l6-15 6 15h-3l7 14h-5l10 18ZM61 102l6-10h-3l7-10 6 10h-3l7 9ZM83 96l-7-5 7-11h-4l6-9h-3l6-14 6 14h-3l6 10h-4l10 14Z"/>
      <path fill="none" stroke="${tint}" stroke-width="1.1" d="M28 94l9-8-3 7m50-9 4-4m-72 21 35 7"/>`,
  },
  {
    name: "梯田",
    draw: ([ink, mid, tint, sun, page]) => `
      <circle cx="76" cy="36" r="14" fill="${sun}"/>
      <path fill="${tint}" d="M6 51 24 42l16 6 19-9 15 6 16-10 22 7v27H8Z"/>
      <path fill="${mid}" d="M7 55q21-13 51-3t55-8v70H7Z"/>
      <path fill="${ink}" d="M9 61q6-4 31-5t39-9q18-8 32 4v64H9Z"/>
      <path fill="${page}" d="M11 62q51-4 63-11-1 6-39 10L9 68Zm100-9Q84 42 62 58l13-3q18-4 36 3Z"/>
      <path fill="${tint}" d="M7 71q13-6 42-8t29-8q11 0 21 5C62 69 63 61 44 72 27 80 6 77 7 78Z"/>
      <path fill="${mid}" d="M93 60q-16 3-24 5-9 1-19 7 36-4 43-12Z"/>
      <path fill="${page}" d="M7 81q41-2 40-7 8-4 41-7l25-10v8C80 81 59 70 48 80S29 87 7 89Z"/>
      <path fill="${sun}" d="M111 69C71 86 74 72 51 83S24 91 7 93v8q25 0 46-10t58-5Z"/>
      <path fill="${tint}" d="M6 105q18 3 49-10t59-5v8Q85 86 65 99q-14 9-56 17Z"/>
      <path fill="${mid}" d="M52 114q37-22 59-10v13Z"/>
      <path fill="${page}" d="M29 51v-8h11v8Zm12 2v-7h8v7Z"/>
      <path fill="${ink}" d="M23 44l10-8 12 8Zm13 3 9-6 10 6Zm-4 0h3v4h-3Zm24 7c-5-20 8-18 4 0Z"/>`,
  },
  {
    name: "竹林",
    draw: ([ink, mid, tint, , page]) => `
      <path fill="${tint}" d="M10 11h14l18 101H31Zm63 0h6l-9 65-5 39h-8Zm19-2h4l14 79v20Z"/>
      <path fill="${mid}" d="M33 115 43 69l1-5 10-55h5l-8 55v5l-8 46Zm66 0L92 89l-2-4-8-53v-5l-4-17h5l6 18 1 4 8 50 3 5 8 28Z"/>
      <path fill="${ink}" d="M42 114 36 79h12l6 35ZM35 76 28 40h11l8 35Zm-8-39-3-4h10l5 4Zm48 78 3-47h10l-3 47ZM79 65l4-39h9l-3 39Zm4-42 1-14h9l-1 14Z"/>
      <path fill="none" stroke="${page}" stroke-width="1" d="M30 43l7 29m3 11 5 28m40-82-4 33m2 10-3 28"/>
      <path fill="none" stroke="${ink}" stroke-width="2" d="M44 78q4-22 35-35M82 67Q65 45 38 36M11 92q38-4 51-17"/>
      <path fill="${ink}" d="M55 56Q53 36 65 21q3 18-10 35Zm2-2q18-4 25-21-17 7-25 21ZM63 51q-2 18-13 29-1-17 13-29Zm2 2q23 6 33 21-20-3-33-21ZM19 43Q33 29 51 39 33 42 19 43ZM48 41Q34 58 21 60q5-16 27-19Zm12 39q11-9 18-27 2 18-18 27Zm1-4Q58 97 69 110l-1-16Zm-8 6q-15 4-24 24 19-6 24-24ZM83 66Q95 41 112 39 101 59 83 66Z"/>`,
  },
  {
    name: "松树",
    draw: ([ink, mid, tint, sun, page], hatch) => `
      <circle cx="30" cy="64" r="10" fill="${sun}"/>
      <path fill="${tint}" d="M6 89q19-24 30-13 7-30 17-3 7-11 12 3 8-10 12-3 14-8 37-12v73H5Z"/>
      <path fill="${page}" d="M8 77h44l-17 4q51 3 74-10v7L63 88H8Z"/>
      <path fill="${mid}" d="M8 85Q32 99 67 91t46-16v44H7Z"/>
      <path fill="${ink}" d="M9 70Q38 84 46 91L60 93 63 98 80 108 79 116H5Z"/>
      <path fill="${hatch}" d="M10 82l61 29H8Z"/>
      <path fill="${ink}" d="M27 89Q57 82 48 71 29 55 56 48L71 36 75 38 63 50Q43 58 58 69 69 80 50 94Z"/>
      <path fill="${ink}" d="M49 74q9-18 40-19l-3 4Q63 62 57 73ZM48 62Q36 44 15 49L16 44Q43 39 51 57Z"/>
      <path fill="${mid}" d="M61 43q-37 2-18-8 0-7 14-7 10-11 25-4 8 1 8 7 16 2 9 9Z"/>
      <path fill="${ink}" d="M42 43q-5-5 12-5-2-6 10-5 10-6 21-1l-8 2q17-4 23 3 8 8-24 5ZM11 51q-6-8 9-10 13-12 31 1l-8 1q12 10-12 8Zm51 8q-10-6 8-9 11-9 23-3 10 0 12 8 5 7-43 4Z"/>
      <path fill="none" stroke="${page}" stroke-width="1.3" d="M40 86q17-4 12-14T51 53M70 38h22m-23 16h9"/>`,
  },
  {
    name: "荷花",
    draw: ([ink, mid, tint, sun, page]) => `
      <path fill="${tint}" d="M8 66q25-14 48-5t55-6v60H8Z"/>
      <path fill="${mid}" d="M10 78q17-7 36-2 35 5 64-7v43H10Z"/>
      <path fill="${ink}" d="M7 94q23-15 46-6l-21 6 26-3c6 10-23 14-51 12ZM66 86c8-19 44-18 46-18v13l-28-1 25 6c-9 10-41 10-43 0Z"/>
      <path fill="none" stroke="${page}" stroke-width="1.6" d="M17 84h17m4 0h9m19 13h34m-67 10h23m4 0h16"/>
      <path fill="none" stroke="${ink}" stroke-width="2.6" d="M56 68q0 26 7 46M86 40q-6 22 4 40"/>
      <path fill="${sun}" stroke="${ink}" stroke-width="1" d="M87 24q-12 12-2 21 11-6 2-21Z"/>
      <path fill="${page}" stroke="${ink}" stroke-width="1.6" d="M58 26Q40 46 58 70 80 51 58 26Z"/>
      <path fill="${sun}" stroke="${ink}" stroke-width="1.5" d="M58 70Q37 57 37 35q20 6 21 28 1-20 21-28-1 25-21 35Z"/>
      <path fill="${page}" stroke="${ink}" stroke-width="1.5" d="M58 73Q37 48 21 51q6 22 37 22ZM58 73Q70 50 97 51 82 76 58 73Z"/>
      <path fill="${sun}" stroke="${ink}" stroke-width="1.5" d="M56 74Q39 74 28 59q23-2 28 15Zm4 0Q78 73 88 59 66 57 60 74Z"/>
      <path fill="${page}" stroke="${ink}" stroke-width="1.6" d="M58 45q-16 17 0 31 16-13 0-31Z"/>
      <path fill="none" stroke="${sun}" stroke-width="1.5" d="M58 57v12"/>`,
  },
  {
    name: "梅花",
    draw: ([ink, , tint, sun, page]) => `
      <path fill="${tint}" d="M9 87Q34 36 93 19l21-5v104H8Z"/>
      <path fill="${page}" d="M10 86q60-49 102-28v15Q53 52 10 96Z"/>
      <path fill="${ink}" d="M7 96q27-1 44-18l6-18 13-12 11-29-5 29 18-17 18-1-20 6-29 28-4 11 22-5 29-21v5L85 75 50 88 31 103l-23 8ZM31 97l6-29-9-28 13 27-3 26Zm43-23 22 4 16 14-22-11-18-3Z"/>
      <circle cx="82" cy="25" r="5" fill="${sun}"/>
      <circle cx="26" cy="47" r="4" fill="${sun}"/>
      <circle cx="88" cy="78" r="6" fill="${sun}"/>
      <circle cx="84" cy="79" r="2" fill="${ink}"/>
      <g fill="${sun}" stroke="${page}" stroke-width="1.3">
        <path d="M45 42C40 21 66 19 61 42 81 31 87 56 66 56 83 72 61 85 54 65 48 87 24 73 40 57 17 58 26 30 45 42Z"/>
        <path d="M89 48C86 34 101 35 98 47 111 40 113 55 101 54 110 65 95 70 94 58 88 70 76 60 86 54 73 54 78 40 89 48Z"/>
      </g>
      <circle cx="53" cy="52" r="5" fill="${ink}"/>
      <circle cx="94" cy="52" r="3" fill="${ink}"/>
      <path fill="none" stroke="${page}" stroke-width="1.4" d="M53 53l-9-5m9 5 6-10m-6 10 10 2m-10-2-8 7m8-7 3 8m-3-8-2-11"/>
      <path fill="${ink}" d="M59 87Q81 74 99 90q-18 7-40-3ZM9 76q21-2 31 17Q20 93 9 76Z"/>`,
  },
  {
    name: "银杏",
    draw: ([ink, mid, tint, sun, page]) => `
      <path fill="${tint}" d="M12 83Q10 24 89 36q35 7 21 70v9H9Z"/>
      <path fill="none" stroke="${ink}" stroke-width="2" d="M24 114Q65 92 68 79M57 91Q83 82 101 87M40 104Q43 92 32 79"/>
      <path fill="${sun}" stroke="${ink}" stroke-width="1.3" d="M68 81Q50 65 26 65l-5-8 1-7 6-8 6-2 1-4 10-4 6-6 10 1 7 21 3-22 7-4 9 4 8 1 1 6 7 4 2 8-3 6Q78 60 68 81Z"/>
      <path fill="none" stroke="${ink}" stroke-width="1.1" d="M68 80Q45 51 25 55M68 79Q41 44 33 43M68 80Q63 58 43 35M68 75Q64 41 56 30M69 77Q71 50 78 27M70 77Q85 42 89 31M70 78Q90 50 101 44"/>
      <path fill="${ink}" d="M36 85Q12 93 6 89L5 53Q20 54 36 85ZM68 112Q81 76 113 70v45Z"/>
      <path fill="${mid}" d="M36 85 15 61l10 21-16-5ZM85 98l24-19-16 20 9 3-29 10Z"/>
      <path fill="none" stroke="${page}" stroke-width="1.1" d="M96 85l-18 20M29 81l-18-8"/>`,
  },
  {
    name: "向日葵",
    draw: ([ink, mid, tint, sun, page]) => `
      <path fill="${tint}" d="M9 94q24-24 47-15t60-16v51H9Z"/>
      <path fill="${ink}" d="M59 115q9-21 4-46h6l-3 30q11-21 41-17-10 19-42 23l-2 10ZM61 109Q26 111 14 78q38-2 47 31Z"/>
      <path fill="none" stroke="${tint}" stroke-width="1.5" d="M25 84q22 5 33 22M74 99l25-13"/>
      <path fill="${sun}" stroke="${ink}" stroke-width="1.1" d="M61 29q-2-9 6-16 5 7 5 16 2-9 11-12 4 7-2 16 9-7 18-5 0 8-11 13 12-2 19 4-2 7-15 8 12 2 14 10-7 6-18 1 12 6 9 16-10-1-17-8 5 10 1 18-8-2-11-16 0 12-7 18-7-5-6-19-4 10-14 13-2-9 7-17-11 9-20 6 0-8 13-15-13 4-20-3 5-7 20-8-14-2-17-10 7-4 19 0-10-7-8-15 8 0 15 10-4-13 2-17 7 5 7 12Z"/>
      <circle cx="65" cy="53" r="22" fill="${ink}" stroke="${page}" stroke-width="1.8"/>
      <circle cx="65" cy="53" r="16" fill="${mid}"/>
      <path fill="${ink}" d="M49 51l4-6 6-6 7-2 9 4 6 9-3 13-11 6-11-3-5-7Z"/>
      <path fill="none" stroke="${sun}" stroke-width="2" d="M58 45l3-2m5 0h3m4 3 2 2m-20 5v3m7-6v2m7-2v3m6 2v3m-12 2h3m-7 1 1 2m10-1 2-1"/>`,
  },
  {
    name: "白鹤",
    draw: ([ink, mid, tint, sun, page]) => `
      <circle cx="77" cy="43" r="24" fill="${sun}"/>
      <path fill="${tint}" d="M9 68q32-13 57 1 28 6 47-6v49H9Z"/>
      <path fill="${mid}" d="M8 82q35-3 60 5t43-7v34H8Z"/>
      <path fill="none" stroke="${page}" stroke-width="1.4" d="M7 92h32m24-7h26m-50 18h24m14-7h30M26 79h17"/>
      <path fill="none" stroke="${ink}" stroke-width="2.4" d="M60 72l-1 26-8 1m17-28 4 16-7 15-5 1"/>
      <g transform="translate(1 3)">
        <path fill="${page}" stroke="${ink}" stroke-width="1.3" d="M39 30Q41 21 55 25q7 4 1 15L46 55Q41 64 50 63 72 45 97 79L73 75Q37 81 36 63 35 53 47 40q8-11-8-10Z"/>
        <path fill="${ink}" d="M20 38 42 27l4 1-5 4Zm22-6q22-8 4 15l4-11ZM49 65Q64 51 79 62L97 80l-15-5 5 5-18-6 3 3Z"/>
        <path fill="${page}" d="M56 63q10-6 23 4-14-5-15 0Zm11 4 12 5-12-2Z"/>
        <path fill="${sun}" d="M41 27q5-8 13-3l1 3Q50 24 41 29Z"/>
        <circle cx="46" cy="29" r="1.1" fill="${ink}"/>
      </g>
      <path fill="${ink}" d="M10 97 24 73l-5 23 13-17-7 20 11-4-26 16ZM89 117l4-30 4 19 10-34 3 40Z"/>`,
  },
  {
    name: "燕子",
    draw: ([ink, mid, tint, sun, page]) => `
      <path fill="${tint}" d="M10 55Q57 67 112 23V79L7 110Z"/>
      <circle cx="78" cy="37" r="19" fill="${sun}"/>
      <path fill="${page}" d="M3 75q39-14 104-7Q69 72 7 88Zm73 6 38-6v4Z"/>
      <g transform="translate(6 6) scale(.9)">
        <path fill="${ink}" d="M16 70Q41 69 56 57C48 55 34 42 25 35L42 41 34 32 48 36 40 25Q68 31 76 45C82 37 86 36 92 39L103 35 94 44C92 51 87 54 79 57 85 73 75 91 59 103L64 87 54 95 60 80 52 88Q54 72 60 67L48 71 23 99 37 72Z"/>
        <path fill="${page}" d="M84 50Q76 61 52 64l12-8Q75 49 84 50Z"/>
        <path fill="${sun}" d="M80 46l12-4q-3 9-11 9Z"/>
        <circle cx="88" cy="41" r="1.5" fill="${page}"/>
        <path fill="${mid}" d="M46 34Q65 39 70 50L56 43ZM68 63Q79 72 62 91l10-21ZM27 88l20-20 10-2Z"/>
      </g>
      <path fill="none" stroke="${ink}" stroke-width="1.1" d="M13 62l21-4M8 66l15-2m58 19 33-8m-48 31 37-7"/>`,
  },
  {
    name: "金鱼",
    draw: ([ink, mid, tint, sun, page]) => `
      <path fill="${tint}" d="M8 63Q23 27 74 32t39 84H8Z"/>
      <path fill="${page}" d="M6 88q35 7 75-29 28-23 37-15v11Q92 53 76 74 49 98 6 98Z"/>
      <path fill="${ink}" d="M47 45Q40 32 73 18q-5 10-2 24L61 55Zm-2 35Q52 98 35 106l1-24ZM73 66Q76 87 62 92l-6-15Z"/>
      <path fill="${sun}" stroke="${ink}" stroke-width="1.6" d="M29 59Q40 36 56 41 70 43 73 59 77 40 102 24 93 49 100 56L82 64Q99 65 102 100 83 96 74 72 50 99 29 76L23 69Z"/>
      <path fill="${page}" d="M24 69Q44 85 65 73 52 89 31 77ZM57 49Q69 56 70 65L56 57Z"/>
      <path fill="${ink}" d="M54 61Q69 60 67 81L54 73ZM51 53q13 12 0 23 7-12 0-23Z"/>
      <circle cx="39" cy="59" r="10" fill="${page}" stroke="${ink}" stroke-width="1.5"/>
      <circle cx="39" cy="59" r="6" fill="${ink}"/>
      <circle cx="41" cy="56" r="2" fill="${page}"/>
      <path fill="none" stroke="${ink}" stroke-width="1.2" d="M77 61l17-23M78 64l16-11M77 71l17 20M79 68l18 11M26 71l8 1"/>
      <circle cx="23" cy="48" r="4" fill="${page}" stroke="${mid}" stroke-width="1.5"/>
      <circle cx="31" cy="39" r="2.5" fill="${page}" stroke="${mid}" stroke-width="1.4"/>
      <circle cx="77" cy="102" r="3" fill="${page}" stroke="${mid}" stroke-width="1.4"/>`,
  },
  {
    name: "熊猫",
    draw: ([ink, mid, tint, sun, page]) => `
      <path fill="${tint}" d="M10 34Q60 11 112 18v96H10Z"/>
      <path fill="${mid}" d="M10 70Q27 73 50 89L82 63q18-8 29-38v91H9Z"/>
      <path fill="${ink}" d="M10 110Q15 82 46 79L80 81q25 4 29 36Z"/>
      <circle cx="34" cy="46" r="15" fill="${ink}"/>
      <circle cx="84" cy="37" r="15" fill="${ink}"/>
      <g transform="rotate(-9 60 66)">
        <path fill="${page}" stroke="${ink}" stroke-width="1.6" d="M24 69C24 17 94 14 97 67 105 105 16 105 24 69Z"/>
        <path fill="${ink}" d="M34 60C46 43 58 53 52 63L42 75C34 81 24 77 34 60ZM87 60C75 43 63 53 69 63L79 75C87 81 97 77 87 60Z"/>
        <circle cx="45" cy="61" r="3" fill="${page}"/>
        <circle cx="76" cy="61" r="3" fill="${page}"/>
        <path fill="${ink}" d="M53 72q6-5 15 0-6 13-15 0Z"/>
        <path fill="none" stroke="${ink}" stroke-width="1.8" d="M60 77v4q-4 4-9 0m9 0q4 4 9 0"/>
        <ellipse cx="35" cy="80" rx="5" ry="2" fill="${sun}"/>
        <ellipse cx="86" cy="80" rx="5" ry="2" fill="${sun}"/>
      </g>
      <path fill="${mid}" stroke="${page}" stroke-width="1" d="M71 116l26-60 5 2-26 58Z"/>
      <path fill="${ink}" d="M88 87Q97 64 78 54q2 26 10 33Zm-1 0q26-33 27-4-7-5-27 4Z"/>
      <path fill="${page}" d="M40 90q20 9 31-1l-3 24H52Z"/>`,
  },
  {
    name: "鲸",
    draw: ([ink, mid, tint, sun, page], hatch) => `
      <path fill="${tint}" d="M8 80Q40 47 111 80v38H8Z"/>
      <circle cx="79" cy="36" r="17" fill="${sun}"/>
      <path fill="${mid}" d="M9 84q22-3 36 2t38-2l28-4v34H8Z"/>
      <path fill="${hatch}" d="M9 84q23-1 38 4t64-4v30H8Z"/>
      <g transform="translate(6 6) scale(.9)">
        <path fill="${ink}" d="M27 54Q44 48 59 63t26-4Q71 57 68 43q14 1 20 10 4-11 17-13-1 12-12 18C90 86 64 101 37 86 24 79 18 64 27 54Z"/>
        <path fill="${page}" d="M26 67Q46 87 75 81 62 94 37 85 30 81 26 67Z"/>
        <path fill="none" stroke="${mid}" stroke-width="1" d="M32 74q6 8 11 12M39 78q6 7 12 10M47 81l10 7"/>
        <circle cx="47" cy="66" r="3" fill="${page}"/>
        <circle cx="48" cy="66" r="1.7" fill="${ink}"/>
        <path fill="${ink}" d="M53 71q-4 23 17 25l-3-18Z"/>
        <path fill="${mid}" d="M41 51Q37 38 27 39c-7 0-6-8 1-6q7 1 12 9c-6-21 9-23 6-13l-3 13q8-16 16-12 6 6-4 6-9 0-12 15Z"/>
        <circle cx="29" cy="44" r="2.5" fill="${mid}"/>
        <circle cx="51" cy="42" r="2" fill="${mid}"/>
      </g>
      <path fill="${ink}" d="M9 104l15-7q12 10 28 4t26-1q11-10 34-7v24H8Z"/>
      <path fill="${page}" d="M8 107q9-5 33 0l-24-1Zm54 2q23-6 48-5v2Z"/>`,
  },
  {
    name: "骆驼",
    draw: ([ink, mid, tint, sun, page], hatch) => `
      <circle cx="74" cy="40" r="23" fill="${sun}"/>
      <path fill="${tint}" d="M8 58Q47 37 112 63v54H8Z"/>
      <path fill="${mid}" d="M10 58q40 9 100-3l3 14Q61 79 11 66Z"/>
      <g transform="translate(6 0) scale(.9 1)">
        <path fill="${ink}" d="M23 41Q24 39 27 39q2-5 7-4l4-3-1 9Q43 63 48 46C53 28 60 48 62 47 74 24 78 53 84 53q6 3 7 17L95 76Q84 73 83 63L81 72 87 92 80 93 80 90 74 74 67 91 61 91 63 87 68 66 52 65 47 86 50 91 42 91 43 75 37 88 37 92 30 92 36 81 42 61Q35 61 32 45l-9 1Z"/>
        <path fill="${page}" d="M29 39l3-2 1 1-4 2ZM24 43l5-1-4 2Z"/>
        <path fill="${sun}" d="M46 52q15 4 29-2l-3 10H49Z"/>
        <path fill="none" stroke="${page}" stroke-width="1.4" d="M46 53l14 4 14-6M53 52v6m14-6v5"/>
      </g>
      <path fill="${ink}" d="M8 99q40-15 103-9v29H8Z"/>
      <path fill="${hatch}" d="M8 100q26-10 75-5L10 114Z"/>
      <path fill="${page}" d="M7 98q17-9 40-5L9 101ZM71 100l35-6v5Z"/>`,
  },
  {
    name: "骏马",
    draw: ([ink, mid, tint, sun, page], hatch) => `
      <path fill="${tint}" d="M10 63 105 9h10v106H7Z"/>
      <path fill="${mid}" d="M13 111 110 47v66Z"/>
      <path fill="${hatch}" d="M10 104 104 60l-9 21-88 32Z"/>
      <path fill="${ink}" d="M48 36Q58 20 77 32l-3-5q13 5 20 19l-7-5q10 13 23 16l-7 2-10-4q5 10 18 15l-9 1q-7-2-11-6 5 12 18 19l-14-4 14 27v11H45Q72 97 65 64Z"/>
      <path fill="${page}" stroke="${ink}" stroke-width="2" d="M22 77l17-27q0-11 8-15l-2-15q7 1 10 13l7-9 2 12Q79 44 82 68l15 38-42 10Q77 91 63 66l-9 2-16 18Q26 97 22 77Z"/>
      <path fill="${ink}" d="M50 33Q44 48 29 51q7-7 12-16L35 40q3-10 15-7ZM47 48q9-4 12 0-6 7-12 0ZM24 76q11-3 13 12-9 5-13-12ZM55 67Q70 56 66 51l6 7q3 8-17 9Z"/>
      <path fill="${mid}" d="M62 36Q79 48 72 70L89 106 68 110q14-22-1-41 9-8-5-33Z"/>
      <path fill="none" stroke="${sun}" stroke-width="3" d="M30 64l14 16M40 76Q59 61 64 40M44 79Q60 93 95 76"/>
      <circle cx="54" cy="47.8" r="1.1" fill="${page}"/>
      <circle cx="42" cy="76" r="4" fill="${sun}" stroke="${ink}" stroke-width="1.5"/>`,
  },
  {
    name: "石桥",
    draw: ([ink, mid, tint, sun, page], hatch) => `
      <circle cx="48" cy="46" r="16" fill="${sun}"/>
      <path fill="${tint}" d="M8 61Q26 45 42 57L60 68Q96 48 112 55v64H8Z"/>
      <path fill="${mid}" d="M9 75q26-12 41-4t60-9v52H9Z"/>
      <path fill="${page}" d="M44 74h37l-16-3Z"/>
      <path fill="${tint}" d="M51 81h28l-28 2-11 3 32 3H43Z"/>
      <path fill="${hatch}" d="M9 92h19l26 21H9ZM112 86H98l-23 27h38Z"/>
      <path fill="${ink}" d="M9 63C29 61 34 43 59 43S91 61 111 63V77H80a21 21 0 0 0-42 0H9Z"/>
      <path fill="none" stroke="${ink}" stroke-width="2" d="M8 57C27 56 34 37 59 37S91 56 111 57M19 54v10m13-17v11m13-18v12m14-15v11m14-8v11m13-4v10m13-3v11"/>
      <path fill="none" stroke="${page}" stroke-width="1.6" d="M35 77a24 24 0 0 1 48 0M10 65C29 63 36 45 59 45S90 63 111 65"/>
      <path fill="none" stroke="${page}" stroke-width="1" d="M32 68l4 1m4-10 3 3m6-10 1 4m9-7v4m10-1-1 4m10 3-3 3m11 6-4 1"/>
      <path fill="${ink}" d="M8 77h30a21 21 0 0 0 42 0h31v9L84 89Q60 121 33 89L8 88Z"/>
      <path fill="none" stroke="${page}" stroke-width="2" d="M8 77h46m10 0h48M16 83h28m38 0h13M35 88h15m20 3h32m-63 5h21m-44 6h33m9 0h29m-28 5h51"/>
      <path fill="${ink}" d="M65 9Q89 23 111 22V8ZM72 13q3 21-5 20l5-11-7 6ZM86 14q-4 25-12 27l7-12-6 4Zm6 2q6 28-9 33l8-19-7 9Zm11-4q6 19-1 29l-2-11-2 8Z"/>`,
  },
  {
    name: "宝塔",
    draw: ([ink, mid, tint, sun, page], hatch) => `
      <circle cx="81" cy="49" r="22" fill="${sun}"/>
      <path fill="${tint}" d="M7 82Q30 50 55 77 80 69 115 44v75H8Z"/>
      <path fill="${mid}" d="M10 67q31 17 52 28l49-22v41H8Z"/>
      <path fill="${hatch}" d="M8 71l59 29-59 16Z"/>
      <path fill="${ink}" d="M40 100l6-26 5-33h18l4 33 8 26ZM58 20l2-6 2 6v13h-4Z"/>
      <path fill="${sun}" d="M53 39h14v7H53ZM50 52h20v7H50ZM48 66h24v8H48ZM43 81h34v14H43Z"/>
      <path fill="none" stroke="${ink}" stroke-width="2" d="M56 40v6m8-6v6M54 53v7m6-7v7m6-7v7M51 66v8m6-8v8m6-8v8m6-8v8M49 81v13m22-13v13"/>
      <path fill="${ink}" stroke="${page}" stroke-width="1.1" d="M40 30q11 5 20-6 9 11 20 6l-7 9H47ZM36 43q13 4 17-1h14q4 5 17 1l-8 9H44ZM32 56q14 6 18-1h20q4 7 18 1L79 66H41ZM28 70q15 6 20-1h24q5 7 20 1L82 81H38Z"/>
      <path fill="${ink}" d="M54 96v-9q6-9 12 0v9ZM8 95l16 4 14-8 47 2 29-13v36H7Z"/>
      <path fill="${page}" d="M47 97h25l-3 2H44Zm-6 5h27l-4 2H37Zm-7 6h29l-4 2H29Z"/>
      <circle cx="60" cy="22" r="3.5" fill="${ink}"/>`,
  },
  {
    name: "胡同",
    draw: ([ink, mid, tint, sun, page]) => `
      <path fill="${tint}" d="M7 8h106v108H7Z"/>
      <path fill="${page}" d="M31 67h58v15H31ZM28 106l29-30h8l40 40H28Z"/>
      <path fill="${mid}" d="M38 72l7-8 18-2 4 4h18v6ZM62 70V49l-9 12 6-12-7-5 8 3 4-16v16l17-15-16 20v19Z"/>
      <path fill="${ink}" d="M61 70q-5-24-16-20l-9-8 15 4-6-9 10 11 4-8 5 26ZM47 67h25v3H47Zm6 4h5v6h-5Zm10 0h6v6h-6Z"/>
      <path fill="${page}" d="M6 44l46 22v15L6 111Z"/>
      <path fill="${ink}" d="M7 35l45 29 3-1-3 6L8 53ZM17 58l16 6v19l-16 7ZM37 66l10 2v12l-10 2Z"/>
      <path fill="none" stroke="${tint}" stroke-width="1.5" d="M22 62v21m5-18v17m-9-9 14-1"/>
      <path fill="${mid}" d="M7 96l45-17v4L6 113Z"/>
      <path fill="${ink}" d="M8 107l44-25v2L35 96l23-3-30 8-11 14H8Z"/>
      <path fill="${mid}" d="M67 62l47-32v85L68 82Z"/>
      <path fill="${ink}" d="M63 61L112 14v33L67 66ZM69 69l8-4v20l-8-5ZM84 62l29-14v68l-29-22Z"/>
      <path fill="none" stroke="${tint}" stroke-width="1.7" d="M72 54l40-33M79 54l30-21M90 52l19-11M89 64v28m9-31v37"/>
      <path fill="${ink}" d="M77 44h4v35h-4Zm-5 3h14v28H72Z"/>
      <ellipse cx="79" cy="61" rx="11" ry="12" fill="${sun}" stroke="${page}" stroke-width="1.2"/>
      <path fill="none" stroke="${ink}" stroke-width="1.1" d="M78 50q-9 10 0 22m3-22q8 10 0 22"/>
      <path fill="${sun}" d="M77 75h4l1 9h-6Z"/>
      <path fill="${ink}" d="M70 81l41 24v11H89l-16-13 13 3-17-17 10 3Z"/>`,
  },
  {
    name: "火车",
    draw: ([ink, mid, tint, sun, page], hatch) => `
      <path fill="${tint}" d="M6 9h110v111H6Z"/>
      <path fill="${page}" d="M54 46q2-13-3-14c-14 4-15-14 0-11 4-11 18-10 23-6q10-13 27-6h14v23q-9-6-16-4-9 9-22 1-3 7-11 4-9 3-7 14Z"/>
      <path fill="${mid}" d="M6 70l21-16 14 8 21-11 31 10 23-19v71H6Z"/>
      <path fill="${hatch}" d="M7 70l29-10 70 13v43H8Z"/>
      <path fill="${ink}" d="M37 44v-6h16v6ZM41 43l-2 15h12l-1-15ZM65 39l32 15v27L58 91V39ZM60 35l35 12 6 8-44-15Z"/>
      <path fill="${page}" d="M66 44l12 5v10l-12-4Zm16 7 9 4v10l-9-4Z"/>
      <path fill="${ink}" d="M38 55l36 1 22 12 18 6v10L70 95 15 94 23 80Z"/>
      <circle cx="46" cy="70" r="21" fill="${ink}" stroke="${page}" stroke-width="2"/>
      <circle cx="46" cy="70" r="15" fill="${mid}"/>
      <circle cx="46" cy="70" r="12" fill="${ink}"/>
      <circle cx="46" cy="70" r="7" fill="${sun}"/>
      <circle cx="46" cy="50" r="5" fill="${page}" stroke="${ink}" stroke-width="1.5"/>
      <path fill="none" stroke="${page}" stroke-width="1.6" d="M71 62l40 14M72 70l39 10m-37-2 23 2"/>
      <path fill="${sun}" stroke="${ink}" stroke-width="1.7" d="M20 83h52v7H20Z"/>
      <path fill="${ink}" d="M6 112l26-22h8l-16 22Zm62 0L53 90h9l24 22ZM24 91h44l8 11H16Z"/>
      <path fill="none" stroke="${page}" stroke-width="1.4" d="M30 92l-5 8m12-8-2 8m10-8v8m8-8 3 8m4-8 6 8"/>
      <path fill="${sun}" d="M11 104h91v3H11Z"/>
      <path fill="${ink}" stroke="${page}" stroke-width="1.4" d="M75 89a8 8 0 0 1 16-5 8 8 0 0 1-16 5Zm18-5a5 5 0 1 1 10-2 5 5 0 0 1-10 2Z"/>
      <circle fill="${sun}" cx="83" cy="86.5" r="4"/>
      <circle fill="${sun}" cx="98" cy="83" r="2.5"/>
      <path fill="none" stroke="${page}" stroke-width="1.5" d="M83 88l15-4"/>`,
  },
  {
    name: "自行车",
    draw: ([ink, mid, tint, sun, page], hatch) => `
      <circle cx="76" cy="38" r="17" fill="${sun}"/>
      <path fill="${tint}" d="M8 87q25-30 55-16 17 5 49-8v54H8Z"/>
      <path fill="${mid}" d="M6 99q49-13 110-5v22H6Z"/>
      <path fill="${hatch}" d="M8 97h110v18H8Z"/>
      <g transform="translate(6 8) scale(.9)">
        <circle cx="39" cy="76" r="17" fill="${page}" stroke="${ink}" stroke-width="3.2"/>
        <circle cx="82" cy="76" r="17" fill="${page}" stroke="${ink}" stroke-width="3.2"/>
        <path fill="none" stroke="${tint}" stroke-width="1.3" d="M22 76h34M27 64l24 24M27 88l24-24M39 59v34M65 76h34M70 64l24 24M70 88l24-24M82 59v34"/>
        <path fill="none" stroke="${ink}" stroke-width="2.8" d="M82 76 69 40l10-5M73 51 57 76 39 76 50 51H73M57 76 48 44"/>
        <path fill="${ink}" d="M40 41q5-3 17 0l-1 3-12 2q-5 0-4-5ZM70 40l-2-4 14-5 1 4Z"/>
        <path fill="${sun}" stroke="${ink}" stroke-width="1.6" d="M79 43l19-3-2 13-14 2Z"/>
        <path fill="none" stroke="${ink}" stroke-width="1" d="M84 46l1 7m3-9 1 8m3-9 1 8M80 50l17-3"/>
        <circle cx="57" cy="76" r="4" fill="${sun}" stroke="${ink}" stroke-width="2"/>
        <path fill="none" stroke="${ink}" stroke-width="2" d="M57 76l-1 9h7M23 56h23M26 56l13 20"/>
      </g>`,
  },
  {
    name: "龙舟",
    draw: ([ink, mid, tint, sun, page], hatch) => `
      <path fill="${tint}" d="M4 65q26-30 48-19l16-7 46 20v45H7Z"/>
      <g transform="translate(-8 0)">
        <path fill="${sun}" d="M62 67Q44 67 31 60l13-4-20-18 28 4-5-15 15 12Z"/>
        <path fill="${tint}" d="M8 65l18-5 14 7 40-13 45 8v46H8Z"/>
        <path fill="${mid}" d="M8 77h117v40H8Z"/>
        <path fill="${hatch}" d="M8 78h117v28H8Z"/>
        <path fill="${ink}" d="M9 68Q64 87 55 62L34 61l15-8-19-9 24 2-12-12 18 6-4-17 10 8L82 17 74 34 90 32 80 43l9 11 9-5 5 15-23 1 6 8 10 2-3 7-12-3-10-11Q66 105 8 92Z"/>
        <path fill="${sun}" d="M9 73q50 17 50-6l7-5 7 3Q67 97 9 88ZM50 52l21-13 12 17 13-1 2 6-17 2-11-6-18 3Z"/>
        <path fill="${page}" d="M72 42q13 8 4 13-9 4-12-9ZM84 66l4 6 4-7 4 4 2-5Z"/>
        <circle cx="73" cy="49" r="3" fill="${ink}"/>
        <circle cx="94" cy="58" r="1.7" fill="${ink}"/>
        <path fill="none" stroke="${page}" stroke-width="1.6" d="M48 60l9-3M25 81l6 6 7-5 7 4 6-5m16-10q-3 12-13 14M63 39l3-2 7-6"/>
        <path fill="${ink}" stroke="${page}" stroke-width="1" d="M20 69l4-3 18 26-1 9-6-4ZM33 70l4-3 18 25-2 9-6-5Z"/>
        <path fill="${ink}" d="M-2 96q5-8 24 1t20 0 21-1 19-3 38-5v27H-2Z"/>
        <path fill="${page}" d="M12 99q6-8 16 1-8-3-16-1Zm25 7q17-13 26-6-11-1-26 6Zm33-7q30-9 45-13l-5 5Z"/>
        <path fill="none" stroke="${ink}" stroke-width="1.7" d="M83 54Q103 33 111 48t-5 8M87 80q11 9 25 2"/>
      </g>`,
  },
  {
    name: "风筝",
    draw: ([ink, mid, tint, sun, page], hatch) => `
      <path fill="${tint}" d="M6 48Q46 18 113 28v89H6Z"/>
      <path fill="${page}" d="M8 51q4-5 11-3 6-12 14-3 9-3 12 6ZM71 79q3-7 9-5 2-15 15-7 13-7 19 10Z"/>
      <path fill="${mid}" d="M8 98q38-15 55-4t53 0v22H8Z"/>
      <path fill="${hatch}" d="M12 98q38-11 60 3l39 3v17H7Z"/>
      <path fill="${ink}" d="M9 110q15-11 28-8l15 4 16-4q21-13 49-8v23H9Z"/>
      <path fill="none" stroke="${ink}" stroke-width="1.8" d="M54 64C52 85 26 64 34 90S64 112 47 132"/>
      <path fill="${sun}" stroke="${ink}" stroke-width="2" d="M34 35 72 17 94 49 54 72Z"/>
      <path fill="${page}" d="M36 35 65 43 72 19ZM54 71 65 43 92 49Z"/>
      <path fill="none" stroke="${ink}" stroke-width="1.6" d="M72 18 54 72M34 35 94 49"/>
      <path fill="${sun}" stroke="${ink}" stroke-width="1.3" d="M38 68l8 7 6-7-1 12-6-5-9 3ZM26 94l8-6-5-9 12 3-6 6 2 8ZM38 107l5-7-1-10 10 7-9 4 1 9Z"/>
      <path fill="none" stroke="${mid}" stroke-width="1.2" d="M74 84l40-1M10 56l20-1m54 4 28-1"/>`,
  },
  {
    name: "灯笼",
    draw: ([ink, mid, tint, sun, page], hatch) => `
      <path fill="${tint}" d="M10 19l101 18v80H8Z"/>
      <path fill="${ink}" d="M35 8h78v25l-26-4-32-8ZM57 13h5v21h-5Z"/>
      <path fill="${page}" d="M52 12l58 12v2L59 16Z"/>
      <path fill="${mid}" d="M8 89Q43 67 112 83v31H8Z"/>
      <path fill="${hatch}" d="M9 92l46-13-5 39H8Z"/>
      <path fill="${ink}" d="M49 29h22v8H49ZM47 79h26v7H47Z"/>
      <path fill="${sun}" stroke="${ink}" stroke-width="2" d="M47 35H73C99 36 103 75 73 80H47C17 75 21 36 47 35Z"/>
      <path fill="none" stroke="${ink}" stroke-width="1.4" d="M46 35C29 45 29 70 46 80M54 35C46 47 46 68 54 80M66 35C74 47 74 68 66 80M74 35C91 45 91 70 74 80"/>
      <path fill="${page}" d="M61 38l-1 37-3-35ZM49 31h22v1H49ZM49 82h22v1H49Z"/>
      <path fill="${ink}" d="M57 85h6v13h-6Z"/>
      <path fill="${sun}" stroke="${ink}" stroke-width="1.5" d="M56 94h8l4 20H52Z"/>
      <circle cx="60" cy="91" r="4" fill="${sun}" stroke="${ink}" stroke-width="1.3"/>
      <path fill="none" stroke="${page}" stroke-width="1" d="M59 96l-1 13m4-13v11"/>
      <path fill="${ink}" d="M8 109q13-13 34-9l18 17H8ZM76 113q14-13 37-12v16Z"/>`,
  },
  {
    name: "纸伞",
    draw: ([ink, , tint, sun, page]) => `
      <path fill="${tint}" d="M6 11h107v104H6Z"/>
      <path fill="none" stroke="${page}" stroke-width="1.6" d="M36 21l5-11M19 60l13-23M101 98l10-19M78 46l19-34M70 34l15-24M15 115l20-30M47 119l10-19"/>
      <path fill="${ink}" d="M60 60l4 2-13 42h-4Z"/>
      <g transform="rotate(16 62 64)">
        <path fill="${sun}" stroke="${ink}" stroke-width="1.8" d="M15 70 17 54 25 39 39 29 60 21 81 29 95 39 103 54 105 70 87 67 69 69 50 69 32 67Z"/>
        <path fill="${page}" d="M15 70 60 22 32 67ZM105 70 87 67 60 22ZM26 39 40 30 60 22ZM80 30 94 39 60 22Z"/>
        <path fill="${page}" d="M40 56l2-4 8 1 10 1 10-1 8-1 2 4-10 1-10 1-10-1Z"/>
        <path fill="none" stroke="${ink}" stroke-width="1.3" d="M15 70 60 22 105 70M32 67 60 22 87 67M50 69 60 22 69 69"/>
        <path fill="${ink}" d="M15 70l17-3 18 2h19l18-2 18 3-14 10-17 7H46L29 80Z"/>
        <path fill="none" stroke="${tint}" stroke-width="1.4" d="M29 69l23 13M43 69l13 14m4-14v14m17-14L64 83m27-14L68 83"/>
        <path fill="${ink}" d="M57 24v-8h6v8Z"/>
      </g>
      <path fill="none" stroke="${ink}" stroke-width="4" d="M50 100q-3 11-13 5-4-3-1-9"/>`,
  },
  {
    name: "茶壶",
    draw: ([ink, mid, tint, sun, page], hatch) => `
      <path fill="${tint}" d="M7 41Q42 31 56 46t57-12v74H8Z"/>
      <path fill="${mid}" d="M8 83h104v34H8Z"/>
      <path fill="${hatch}" d="M8 87h104v31H8Z"/>
      <ellipse cx="63" cy="96" rx="43" ry="5" fill="${ink}"/>
      <g transform="translate(12 0) scale(.8 1)">
        <path fill="none" stroke="${ink}" stroke-width="7" d="M76 56C103 35 109 75 78 81"/>
        <path fill="${ink}" d="M49 53C30 62 22 92 50 95h22c23-2 21-32 2-42Z"/>
        <path fill="${ink}" d="M45 83q-11-1-16-15-3-12-13-14l2-4q13-2 20 12l10 4Z"/>
        <path fill="${mid}" d="M38 76Q42 49 68 56 41 64 49 91q-13-4-11-15Z"/>
        <path fill="${sun}" d="M45 53q6-13 17-13 10 0 17 13Z"/>
        <path fill="${ink}" d="M39 50h45v4H39Z"/>
        <circle cx="62" cy="39" r="5" fill="${ink}"/>
        <path fill="${page}" d="M38 54h45v2H38ZM45 88h32l-4 2H48ZM16 51l14 2-1 2-13-2Z"/>
        <path fill="none" stroke="${page}" stroke-width="1.5" d="M57 71q8 2 16-5m-13 6 7 6"/>
        <path fill="${sun}" d="M60 69q-6-11 6-12-1 7-6 12Zm7 0q4-9 11-5-4 4-11 5Zm-1 7q7 4 12-3-8-3-12 3Z"/>
      </g>
      <path fill="${mid}" d="M31 48q-8-12 9-17 9-4 3-16 16 13-1 20-11 5-11 13Zm10-4q0-8 11-12 6-3 4-9 7 8-3 12Z"/>`,
  },
  {
    name: "邮筒",
    draw: ([ink, mid, tint, sun, page], hatch) => `
      <path fill="${tint}" d="M10 54l50-28q28 10 52-3v92H8Z"/>
      <path fill="${mid}" d="M8 69l16-5 17 6 15-5 20 4 15-14 24 8v51H8Z"/>
      <path fill="${hatch}" d="M7 72h106v40H7Z"/>
      <path fill="${ink}" d="M8 94h104v26H8Z"/>
      <path fill="${sun}" stroke="${ink}" stroke-width="2" d="M39 99V41H81V99Z"/>
      <path fill="${ink}" d="M39 41h42v4H39Zm35 3h7v61h-7ZM33 41q0-9 11-11 4-8 16-8 12 0 16 8 11 2 11 11ZM36 91h48v7H36Zm-3 8h54v6H33Z"/>
      <circle cx="60" cy="21" r="4" fill="${ink}"/>
      <path fill="none" stroke="${page}" stroke-width="1.4" d="M41 34h38M35 39h50M43 46v42M37 98h46"/>
      <path fill="${ink}" stroke="${page}" stroke-width="1.1" d="M46 51q11-5 24 0v9H46Z"/>
      <path fill="${page}" d="M49 54h18v2H49ZM48 68h20v14H48Z"/>
      <path fill="none" stroke="${ink}" stroke-width="1.5" d="M48 68l10 8 10-8M48 82l8-8m5 0 7 8"/>
      <path fill="${page}" d="M9 108q16-3 36 0Zm65-2h36v2Z"/>
      <path fill="${ink}" d="M12 91l3-25 4 11 13-13-6 18 9-6-5 18Zm72 0 7-16 5 3 7-11 8 6v20Z"/>`,
  },
  {
    name: "明月",
    draw: ([ink, mid, tint, sun, page], hatch) => `
      <path fill="${ink}" d="M6 8h109v110H6Z"/>
      <path fill="${mid}" d="M7 78Q18 53 42 59L80 78l34-16v55H8Z"/>
      <circle cx="67" cy="52" r="31" fill="${page}"/>
      <path fill="${tint}" d="M40 40q18-18 41-11-21-16-41 11Zm27 44q26-5 30-25-11 17-30 25Z"/>
      <path fill="${page}" d="M21 49l1-5 2 5 4 1-4 1-2 5-1-5-5-1Zm65-30 1-4 1 4 4 1-4 1-1 4-1-4-4-1Z"/>
      <path fill="none" stroke="${tint}" stroke-width="1.6" d="M74 69h38M85 65h23M11 59h34M31 56h19"/>
      <path fill="${hatch}" d="M8 77q23-7 44 4l16 8h45v27H8Z"/>
      <path fill="${ink}" d="M8 98q40-22 66-6l38 9v17H8Z"/>
      <path fill="${ink}" stroke="${page}" stroke-width="1.1" d="M31 88q-4-12 8-18l5-3q-2-5 2-10-6-4-7-18 7 2 11 14-2-16 2-18 5 6 2 18 6 0 8 7 5 5-6 7 4 8-1 16l6 2-1 3Z"/>
      <circle cx="56" cy="59" r="1.6" fill="${page}"/>
      <circle cx="31" cy="83" r="4" fill="${page}"/>
      <path fill="${sun}" d="M78 94q-1-13 12-17-3 10-12 17Zm2 0q12-11 22-7-11 8-22 7Z"/>
      <path fill="none" stroke="${tint}" stroke-width="1" d="M72 101q9-11 24-27M25 100q19-7 45 0"/>`,
  },
  {
    name: "烟花",
    draw: ([ink, mid, tint, sun, page]) => `
      <path fill="${ink}" d="M7 7h109v111H7Z"/>
      <path fill="${mid}" d="M6 88h9v-9h8v10h7v7h8V85h9v9h9V78h3V66h3v12h5v13h6V80h5v-6h5v6h4v14h6V84h5v-9h4v4h8v36H8Z"/>
      <path fill="${sun}" d="M62 45q-2-24 5-26-4 15-5 26ZM57 44Q53 23 43 26q10 7 14 18ZM54 47Q40 36 34 44q9-2 20 3ZM52 52Q37 51 29 60q12-6 23-8ZM65 46q7-25 20-22-12 8-20 22ZM67 48q11-17 25-12-15 2-25 12ZM69 51q18-9 26 3-13-5-26-3ZM67 55q16-1 17 13-7-9-17-13ZM63 56q9 4 8 15ZM57 55Q47 57 49 76q4-15 8-21Z"/>
      <path fill="${page}" d="M49 52l9-3 2-10 3 9 10 3-10 2-3 10-2-9Z"/>
      <path fill="none" stroke="${page}" stroke-width="1.8" d="M26 47h4m11-13 7 4m4-19 3 6m19-8-2 6m11 10 6-4m9 16 5 1M90 60l5 4M77 66l1 6M34 67l1-12m3 13 6-7m-4 10 10 1m-13 3 5 8m-9-8-5 8m2-12-11 3m11-6-8-5"/>
      <circle cx="35" cy="71" r="3.5" fill="${sun}"/>
      <circle cx="88" cy="26" r="2.2" fill="${page}"/>
      <circle cx="42" cy="55" r="1.4" fill="${page}"/>
      <circle cx="90" cy="70" r="2" fill="${page}"/>
      <path fill="${ink}" d="M6 93l13-1v8h9v-7h11v8h7V90h8v7h14v-8h10v13h8v-9h5v-5h11v7h11v19H6Z"/>
      <path fill="none" stroke="${tint}" stroke-width="2" d="M18 103h5m8-6h5m-5 5h5m34-8h4m14 8h4m3-10h4m-4 5h4"/>`,
  },
  {
    name: "气球",
    draw: ([ink, mid, tint, sun, page], hatch) => `
      <path fill="${tint}" d="M8 48Q57 17 112 27v91H8Z"/>
      <path fill="${page}" d="M10 59q4-10 14-6 1-10 14-5 4-1 9 11Zm62 12q6-6 13-5 3-9 12-6 9-6 16 10Z"/>
      <path fill="${mid}" d="M9 86q28-16 46 6 14 4 22-1 17-16 35-14v39H8Z"/>
      <path fill="${hatch}" d="M9 83q31-10 44 11l-48 9Z"/>
      <path fill="${ink}" d="M8 105q27-16 59-4l31-13 16-1v30H8Z"/>
      <path fill="${sun}" stroke="${ink}" stroke-width="2" d="M53 76C52 66 32 61 32 42 32 10 88 10 88 42 88 61 69 66 67 76Z"/>
      <path fill="${page}" d="M56 75C54 65 41 55 42 40 42 27 53 19 58 19 45 39 57 64 58 75ZM62 75C63 64 75 39 62 19 67 19 78 27 78 40 79 55 66 65 64 75Z"/>
      <path fill="${ink}" d="M38 58Q60 64 82 58L78 62Q60 66 42 62ZM52 73h16v4H52Z"/>
      <path fill="none" stroke="${ink}" stroke-width="1.6" d="M54 75l2 10m10-10-2 10"/>
      <path fill="${sun}" stroke="${ink}" stroke-width="1.6" d="M53 83h14l-2 8H55Z"/>
      <path fill="none" stroke="${page}" stroke-width="1.3" d="M16 106l25-5m39 1 26-8"/>`,
  },
  {
    name: "火箭",
    draw: ([ink, mid, tint, sun, page], hatch) => `
      <path fill="${ink}" d="M6 8h110v110H6Z"/>
      <path fill="${tint}" d="M9 110Q26 85 54 98t60-2v20H8Z"/>
      <path fill="${mid}" d="M10 107q14-11 40-6 30 11 58 1v16H9Z"/>
      <path fill="${hatch}" d="M8 108q19-11 38-4l40 12H8Z"/>
      <path fill="${page}" d="M47 25l1-6 2 6 6 1-6 2-2 6-1-6-6-2ZM85 84l2-6 2 6 5 2-5 1-2 6-2-6-6-1ZM25 47l1-4 2 4 4 1-4 1-2 5-1-5-5-1Z"/>
      <circle cx="75" cy="21" r="1.5" fill="${tint}"/>
      <circle cx="29" cy="80" r="2" fill="${tint}"/>
      <circle cx="93" cy="63" r="2" fill="${tint}"/>
      <g transform="rotate(36 60 60)">
        <path fill="${sun}" d="M54 78Q46 89 60 116 74 89 66 78Z"/>
        <path fill="${page}" d="M57 79q-3 12 3 23 6-11 3-23Z"/>
        <path fill="${sun}" d="M46 55Q31 63 34 91l17-17h18l17 17Q89 63 74 55Z"/>
        <path fill="${page}" d="M49 76Q35 40 60 10 85 40 71 76Z"/>
        <path fill="${tint}" d="M60 11q23 30 11 64h-9q11-35-2-64Z"/>
        <path fill="${sun}" d="M47 33Q52 19 60 10q8 9 13 23Z"/>
        <circle cx="60" cy="50" r="9" fill="${mid}" stroke="${ink}" stroke-width="2"/>
        <path fill="${page}" d="M54 50q1-7 8-6Z"/>
        <path fill="${mid}" d="M48 72h24l-3 7H51Z"/>
        <path fill="${sun}" d="M60 62l4 20-4 7-4-7Z"/>
      </g>`,
  },
  {
    name: "收音机",
    draw: ([ink, mid, tint, sun, page], hatch) => `
      <path fill="${tint}" d="M8 67Q57 32 112 39v76H8Z"/>
      <path fill="${mid}" d="M8 90h103v25H8Z"/>
      <path fill="${hatch}" d="M8 91h104v23H8Z"/>
      <g transform="translate(12 4) scale(.8 .9)">
        <path fill="none" stroke="${ink}" stroke-width="2.3" d="M39 39l46-21"/>
        <circle cx="85" cy="18" r="3" fill="${ink}"/>
        <path fill="none" stroke="${ink}" stroke-width="4" d="M36 52V36h48v16"/>
        <path fill="${ink}" d="M22 46h76q4 0 4 5v40q0 5-4 5H22q-4 0-4-5V51q0-5 4-5Z"/>
        <path fill="${sun}" d="M22 50h76v41H22Z"/>
        <circle cx="43" cy="71" r="17" fill="${page}" stroke="${ink}" stroke-width="2"/>
        <circle cx="43" cy="71" r="14" fill="${ink}"/>
        <circle cx="43" cy="71" r="13" fill="${hatch}"/>
        <path fill="${ink}" stroke="${page}" stroke-width="1.5" d="M64 55h29v13H64Z"/>
        <path fill="none" stroke="${tint}" stroke-width="1.2" d="M67 57v5m4-5v3m4-3v3m4-3v5m4-5v3m4-3v3m3-3v5"/>
        <path fill="none" stroke="${sun}" stroke-width="2" d="M73 58v8"/>
        <circle cx="71" cy="80" r="6" fill="${ink}" stroke="${page}" stroke-width="1.5"/>
        <circle cx="87" cy="80" r="6" fill="${ink}" stroke="${page}" stroke-width="1.5"/>
        <path fill="none" stroke="${page}" stroke-width="1.5" d="M71 80l-2-4m18 4 3-3"/>
        <path fill="${ink}" d="M27 95h12v3H27Zm54 0h12v3H81Z"/>
      </g>`,
  },
  {
    name: "柿子",
    draw: ([ink, mid, tint, sun, page]) => `
      <path fill="${tint}" d="M8 63Q34 80 64 51T111 33v82H8Z"/>
      <path fill="${ink}" d="M10 41Q42 39 77 22L99 9h13L84 25Q75 40 80 54l-6 1-1-21-9-1-20 6-2 33-4 1 1-32Q22 48 10 46Z"/>
      <path fill="${mid}" d="M58 34Q52 8 87 9 77 28 58 34ZM77 35q28-11 36 23-21-5-36-23ZM40 44Q14 42 9 72q29-6 31-28Z"/>
      <g transform="translate(4 0) scale(.9 1)">
        <path fill="${sun}" stroke="${ink}" stroke-width="1.7" d="M55 57Q53 36 76 40 102 34 103 58 103 79 78 77 54 79 55 57Z"/>
        <path fill="${ink}" d="M56 39Q68 36 77 42q10-8 22-4L85 45q8 2 8 9l-15-8q-4 7-14 6l7-7Z"/>
        <path fill="${sun}" stroke="${ink}" stroke-width="1.7" d="M21 80Q21 59 43 63 69 58 70 81 70 102 45 102 19 103 21 80Z"/>
        <path fill="${ink}" d="M23 63q11-5 20 0 11-7 21-3l-15 7q7 3 8 10l-13-8q-6 7-15 6l9-9Z"/>
        <path fill="${page}" d="M59 58q1-7 6-5l-3 10Zm-33 22q2-5 6-4l-3 10Z"/>
      </g>
      <path fill="${mid}" d="M61 102q17-30 48-16-17 23-48 16Z"/>
      <path fill="none" stroke="${page}" stroke-width="1.4" d="M71 99l31-11M96 46l13 9M14 66l21-18M67 26l12-11"/>`,
  },
];

// The edge: teeth 7 apart, cut as half circles.
const EDGE =
  "M4 4h1.3" +
  "a2.2 2.2 0 0 0 4.4 0h2.6".repeat(15) +
  "a2.2 2.2 0 0 0 4.4 0H116v1.3" +
  "a2.2 2.2 0 0 0 0 4.4v2.6".repeat(19) +
  "a2.2 2.2 0 0 0 0 4.4V144h-1.3" +
  "a2.2 2.2 0 0 0 -4.4 0h-2.6".repeat(15) +
  "a2.2 2.2 0 0 0 -4.4 0H4v-1.3" +
  "a2.2 2.2 0 0 0 0 -4.4v-2.6".repeat(19) +
  "a2.2 2.2 0 0 0 0 -4.4Z";

/** The tabby is the user's own, in its own colors. */
const own = pictures.findIndex(({ name }) => name === "狸花");
const others = pictures.toSpliced(own, 1);

/** Which of them somebody writes with, by their address; the user has none here. */
function kept(by: string): [Picture, Inks] {
  if (!by) return [pictures[own], palettes[2]];
  // Any number will do to start from. With this one, the people in the sample mailbox get what suits them.
  let hash = 769119407;
  for (const char of by.toLowerCase()) hash = Math.imul(hash ^ char.codePointAt(0)!, 16777619);
  hash ^= hash >>> 13;
  return [others[(hash >>> 0) % others.length], palettes[(hash >>> 18) % palettes.length]];
}

/** Below the picture, the initial of whose stamp it is. */
function signed(letter: string, [ink, , , , paper]: Inks) {
  // The digits of Georgia hang below the line.
  const [font, size, y] = letter < "A" || letter > "⺀" ? ["Songti SC", 42, 128] : ["Georgia", 46, 129.3];
  return `<path d="M10 92h100v46H10Z" fill="${ink}"/>
<text x="60" y="${y}" text-anchor="middle" font-size="${size}" font-weight="900" font-family="${font}, serif" fill="${paper}">${letter}</text>`;
}

/** How much of red, green and blue is in every shade from the darkest ink to the paper. */
const shades = (inks: string[]) =>
  [1, 3, 5].map((at) => inks.map((ink) => (parseInt(ink.slice(at, at + 2), 16) / 255).toFixed(3)).join(" "));

const GREY = ".3 .59 .11 0 0";
/**
 * A photo, printed in the inks of a stamp. What is lighter or darker than its
 * surroundings counts more than how light the photo is, so that a dark one and
 * a pale one come out alike.
 */
function printed(photo: string, [ink, second, wash, , paper]: Inks) {
  const [red, green, blue] = shades([ink, second, wash, paper]);
  return `<filter id="p" x="0" y="0" width="1" height="1" color-interpolation-filters="sRGB">
<feColorMatrix values="${GREY} ${GREY} ${GREY} 0 0 0 1 0" result="grey"/>
<feGaussianBlur stdDeviation="22"/>
<feColorMatrix values="1 0 0 0 0 0 1 0 0 0 0 0 1 0 0 0 0 0 0 1" result="around"/>
<feComposite in="grey" in2="around" operator="arithmetic" k2="2.7" k3="-1.95" k4=".25"/>
<feComponentTransfer><feFuncR type="table" tableValues="${red}"/><feFuncG type="table" tableValues="${green}"/><feFuncB type="table" tableValues="${blue}"/></feComponentTransfer>
</filter>
<g filter="url(#p)"><rect x="10" y="10" width="100" height="128" fill="#fff"/>
<image x="10" y="10" width="100" height="128" preserveAspectRatio="xMidYMid slice" href="${photo}"/></g>`;
}

/** Fine lines in the colour of the paper, over what is printed. */
const hatch = ([, , , , paper]: Inks) =>
  `<pattern id="h" width="3" height="3" patternUnits="userSpaceOnUse"><path d="M0 1.5h3" stroke="${paper}" stroke-width="1.2" opacity=".8"/></pattern>`;

/**
 * The stamp of whoever has this address, as an SVG: with a photo of them, or
 * with a picture and the initial of their name. For a logo the place of the
 * picture stays empty.
 */
export function stamp(by: string, letter: string, on?: { photo?: string; logo?: string } | null) {
  const [picture, inks] = kept(by);
  const [ink, , , , paper] = inks;
  const drawn = picture.draw(inks, "url(#h)");
  const print = on?.photo
    ? printed(on.photo, inks)
    : by
      ? `${on?.logo ? "" : `<g transform="translate(0 -3)">${drawn}</g>`}${signed(letter, inks)}`
      : // The user knows whose this is.
        `<g transform="translate(60 74) scale(1.3) translate(-60 -61)">${drawn}</g>`;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="128" height="156" viewBox="-4 -2 128 156">
<defs>
${hatch(inks)}
<clipPath id="c"><rect x="11" y="11" width="98" height="126"/></clipPath>
<filter id="s" x="-10%" y="-10%" width="120%" height="125%"><feGaussianBlur stdDeviation="1.5"/></filter>
</defs>
<path d="${EDGE}" transform="translate(0 2)" fill="#0d1c2e" opacity=".34" filter="url(#s)"/>
<path d="${EDGE}" fill="#fffcf2"/>
<g clip-path="url(#c)">
<rect x="10" y="10" width="100" height="128" fill="${paper}"/>
${print}
<rect x="11.7" y="11.7" width="96.6" height="124.6" fill="none" stroke="${ink}" stroke-width="1.4"/>
</g></svg>`;
}

/** Only what is drawn on that stamp, as a square, which is all there is room for where it is small. */
export function drawn(by: string) {
  const [picture, inks] = kept(by);
  return `<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96" viewBox="16.5 11 87 87">
<defs>${hatch(inks)}</defs>
<rect x="10" y="10" width="100" height="100" fill="${inks[4]}"/>${picture.draw(inks, "url(#h)")}</svg>`;
}

/** The cat of the postmark, for the upper half of a circle of 46 around (50, 50), in the ink of what it is set in. */
export const engraving = `<path fill="none" stroke="currentColor" stroke-width="2.2" stroke-linejoin="round"
    d="M29 34Q28 30 30 27L31 15 42 21Q50 19 58 21L69 15 70 27Q72 30 71 34
       M24 41.5C20 41.5 22 37 25 35Q30 31.8 35 36C38 38 37 41.5 35 41.5Z
       M76 41.5C80 41.5 78 37 75 35Q70 31.8 65 36C62 38 63 41.5 65 41.5Z
       M35 29Q40 32.5 44 30M56 30Q60 32.5 65 29
       M47.4 35H52.6L50 37.4Z
       M44.5 20.7L46 24.8M50 20V26M55.5 20.7L54 24.8"/>
  <path fill="none" stroke="currentColor" stroke-width="1.8"
    d="M27 41V38M32 41V38M68 41V38M73 41V38
       M18 26L26 29M82 26L74 29M14 33L23 32.5M86 33L77 32.5"/>`;
