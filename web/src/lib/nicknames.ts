/**
 * Deterministic, multilingual desk nicknames derived solely from conversation IDs.
 * Pure module: no DOM, no network, no storage, independent of UI language.
 */

export interface Nickname {
  /** Short display name, at most 18 characters. */
  text: string;
  /** BCP-47 language tag for `lang` (e.g. `en`, `zh-Latn`, `zh-Hans`, `ar`). */
  lang: string;
  /** Text direction for RTL scripts (`ar`, `he`). */
  dir: 'ltr' | 'rtl';
}

export interface NamePool {
  lang: string;
  dir: 'ltr' | 'rtl';
  /** `either`: both are usual, as with Chinese names in Latin letters. */
  order: 'given-first' | 'family-first' | 'either';
  spaced: boolean;
  given: readonly string[];
  givenF?: readonly string[];
  family: readonly string[];
  familyF?: readonly string[];
}

export interface NameGroup extends NamePool {
  id: string;
  /** Optional second script/form sharing this group's equal language weight. */
  alt?: NamePool;
}

const latin = (id: string, given: readonly string[], family: readonly string[], order: 'given-first' | 'family-first' = 'given-first'): NameGroup => ({
  id,
  lang: id,
  dir: 'ltr',
  order,
  spaced: true,
  given,
  family,
});

const gendered = (
  id: string,
  given: readonly string[],
  family: readonly string[],
  givenF: readonly string[],
  familyF: readonly string[],
): NameGroup => ({ id, lang: id, dir: 'ltr', order: 'given-first', spaced: true, given, family, givenF, familyF });

/** Twenty balanced language groups. Every entry is everyday, secular, non-brand, and <= 18 chars when combined. */
export const NAME_GROUPS: readonly NameGroup[] = [
  latin(
    'en',
    ['Tommy', 'Jimmy', 'Kim', 'Alex', 'Sam', 'Ben', 'Charlie', 'Emily', 'Grace', 'Hannah', 'Jack', 'Kate', 'Lily', 'Mia', 'Nora', 'Owen', 'Ruby', 'Sophie', 'Toby', 'Ethan', 'Zoe', 'Olivia', 'Caleb', 'Logan', 'Chloe', 'Claire', 'Ryan', 'Liam'],
    ['Baker', 'Bennett', 'Carter', 'Clark', 'Cooper', 'Ellis', 'Fisher', 'Fletcher', 'Grant', 'Green', 'Hall', 'Hayes', 'Hill', 'Hughes', 'Morris', 'Parker', 'Price', 'Reed', 'Shaw', 'Ward', 'Wright'],
  ),
  latin(
    'de',
    ['Lukas', 'Lena', 'Felix', 'Jonas', 'Leon', 'Nele', 'Lea', 'Finn', 'Paul', 'Jan', 'Tim', 'Laura', 'Julia', 'Klara', 'Greta', 'Tobias', 'Moritz', 'Frieda', 'Jule', 'Lina', 'Mila', 'Nico', 'Oskar', 'Anja'],
    ['Bauer', 'Becker', 'Braun', 'Frank', 'Hahn', 'Hartmann', 'Koch', 'Krause', 'Krüger', 'Lange', 'Lehmann', 'Meyer', 'Neumann', 'Peters', 'Richter', 'Schäfer', 'Scholz', 'Seidel', 'Vogel', 'Weber', 'Wolf'],
  ),
  latin(
    'fr',
    ['Lucas', 'Chloé', 'Théo', 'Manon', 'Camille', 'Hugo', 'Inès', 'Zoé', 'Léa', 'Antoine', 'Louis', 'Arthur', 'Julien', 'Bastien', 'Lucie', 'Maëlys', 'Nolan', 'Romane', 'Rémi', 'Salomé', 'Valentin', 'Agathe', 'Benoît', 'Clément'],
    ['Bernard', 'Blanc', 'Bonnet', 'Dupont', 'Faure', 'Fournier', 'Garnier', 'Girard', 'Lambert', 'Laurent', 'Lefèvre', 'Leroy', 'Mercier', 'Moreau', 'Morin', 'Perrin', 'Petit', 'Renard', 'Robert', 'Roux', 'Simon'],
  ),
  latin(
    'es',
    ['Sofía', 'Lucía', 'Valeria', 'Martín', 'Carlos', 'Javier', 'Andrés', 'Elena', 'Paula', 'Clara', 'Álvaro', 'Marcos', 'Raúl', 'Nuria', 'Alba', 'Irene', 'Héctor', 'Adrián', 'Bruno', 'Carmen', 'Daniela', 'Gael', 'Nerea', 'Óscar'],
    ['Alonso', 'Blanco', 'Castro', 'Díaz', 'Flores', 'Gil', 'Gómez', 'Herrera', 'Jiménez', 'López', 'Medina', 'Molina', 'Morales', 'Navarro', 'Ortega', 'Ramos', 'Romero', 'Ruiz', 'Santos', 'Torres', 'Vega'],
  ),
  latin(
    'pt',
    ['Matheus', 'Beatriz', 'Marcelo', 'Larissa', 'Thiago', 'Camila', 'Gustavo', 'Mariana', 'Felipe', 'Letícia', 'Otávio', 'Juliana', 'Leonardo', 'Luiza', 'Henrique', 'Fernanda', 'Caio', 'Breno', 'Vitor', 'Amanda', 'Danilo', 'Isabela', 'Renato', 'Tatiana'],
    ['Almeida', 'Araújo', 'Barbosa', 'Cardoso', 'Carvalho', 'Correia', 'Costa', 'Dias', 'Ferreira', 'Gomes', 'Pires', 'Mendes', 'Moreira', 'Nunes', 'Oliveira', 'Pereira', 'Pinto', 'Ribeiro', 'Rocha', 'Silva', 'Souza'],
  ),
  latin(
    'it',
    ['Luca', 'Giulia', 'Marco', 'Chiara', 'Matteo', 'Sara', 'Enrico', 'Alice', 'Lorenzo', 'Martina', 'Andrea', 'Beatrice', 'Simone', 'Giorgia', 'Federico', 'Federica', 'Alessio', 'Camilla', 'Filippo', 'Elisa', 'Tommaso', 'Marta', 'Nicola', 'Bianca'],
    ['Barbieri', 'Bianchi', 'Colombo', 'Conti', 'Neri', 'Esposito', 'Ferrari', 'Fontana', 'Galli', 'Gatti', 'Greco', 'Lombardi', 'Mancini', 'Marini', 'Moretti', 'Rinaldi', 'Romano', 'Rossi', 'Russo', 'Santoro', 'Serra'],
  ),
  latin(
    'sv',
    ['Astrid', 'Erik', 'Freja', 'Lars', 'Maja', 'Nils', 'Ingrid', 'Emil', 'Linnea', 'Henrik', 'Signe', 'Alma', 'Alva', 'Arvid', 'Ebba', 'Elin', 'Filip', 'Ida', 'Kaja', 'Lova', 'Malte', 'Olle', 'Sander', 'Viktor'],
    ['Berg', 'Bergqvist', 'Dahl', 'Ek', 'Engström', 'Forsberg', 'Holm', 'Holmberg', 'Lind', 'Lindberg', 'Lindholm', 'Lund', 'Norberg', 'Nyström', 'Olsson', 'Sandberg', 'Sjöberg', 'Solberg', 'Strand', 'Sundberg', 'Viklund'],
  ),
  gendered(
    'pl',
    ['Jakub', 'Kacper', 'Szymon', 'Antoni', 'Wojtek', 'Marek', 'Tomek', 'Bartek', 'Franek', 'Jacek', 'Kamil', 'Piotr'],
    ['Adamski', 'Bąk', 'Górski', 'Jaworski', 'Kamiński', 'Kowal', 'Kowalski', 'Kozłowski', 'Król', 'Lis', 'Majewski', 'Mazur', 'Nowak', 'Pawlak', 'Sikora', 'Szewczyk', 'Wójcik', 'Wrona', 'Zając', 'Zieliński'],
    ['Zuzanna', 'Iga', 'Oliwia', 'Alicja', 'Kasia', 'Zofia', 'Agata', 'Basia', 'Magda', 'Milena', 'Nadia', 'Wera'],
    ['Adamska', 'Bąk', 'Górska', 'Jaworska', 'Kamińska', 'Kowal', 'Kowalska', 'Kozłowska', 'Król', 'Lis', 'Majewska', 'Mazur', 'Nowak', 'Pawlak', 'Sikora', 'Szewczyk', 'Wójcik', 'Wrona', 'Zając', 'Zielińska'],
  ),
  latin(
    'tr',
    ['Deniz', 'Ege', 'Cem', 'Emre', 'Berk', 'Kaan', 'Burak', 'Defne', 'Ece', 'Elif', 'Selin', 'Ceren', 'Melis', 'Buse', 'Kerem', 'Mert', 'Arda', 'Barış', 'Derya', 'Pınar', 'Bora', 'Ezgi', 'İrem', 'Ozan'],
    ['Aksoy', 'Arslan', 'Aslan', 'Aydın', 'Çelik', 'Demir', 'Doğan', 'Güneş', 'Kaya', 'Kılıç', 'Koç', 'Kurt', 'Özdemir', 'Özkan', 'Polat', 'Şahin', 'Tekin', 'Yıldırım', 'Yıldız', 'Yılmaz'],
  ),
  latin(
    'vi',
    ['An', 'Anh', 'Bảo', 'Bình', 'Chi', 'Dũng', 'Duy', 'Hà', 'Hải', 'Hân', 'Hạnh', 'Hiếu', 'Hoa', 'Hùng', 'Huy', 'Khanh', 'Lan', 'Linh', 'Long', 'Mai', 'Minh', 'Nam', 'Ngọc', 'Nhung', 'Phong', 'Phúc', 'Quân', 'Quỳnh', 'Tâm', 'Thảo', 'Thu', 'Trang', 'Trung', 'Tú', 'Tùng', 'Vy'],
    ['Nguyễn', 'Trần', 'Lê', 'Phạm', 'Hoàng', 'Huỳnh', 'Phan', 'Vũ', 'Võ', 'Đặng', 'Bùi', 'Đỗ', 'Đinh', 'Ngô', 'Dương', 'Lý'],
    'family-first',
  ),
  latin(
    'hi-Latn',
    ['Aarav', 'Rohan', 'Kabir', 'Vikram', 'Nikhil', 'Ananya', 'Kavya', 'Neha', 'Priya', 'Diya', 'Riya', 'Tanvi', 'Sameer', 'Karan', 'Rajiv', 'Sneha', 'Pooja', 'Asha', 'Varun', 'Nitin', 'Aditi', 'Kunal', 'Ritesh', 'Shreya'],
    ['Bhat', 'Bose', 'Desai', 'Gupta', 'Iyer', 'Joshi', 'Kapoor', 'Kulkarni', 'Malhotra', 'Mehta', 'Nair', 'Patel', 'Rao', 'Sen', 'Sharma', 'Verma'],
  ),
  latin(
    'id',
    ['Budi', 'Bima', 'Dian', 'Eka', 'Fajar', 'Gita', 'Hadi', 'Joko', 'Kartika', 'Lestari', 'Putra', 'Putri', 'Raka', 'Rini', 'Sari', 'Tono', 'Wulan', 'Yanto', 'Bagus', 'Citra', 'Dwi', 'Hendra', 'Rizki', 'Tia'],
    ['Gunawan', 'Hidayat', 'Kusuma', 'Nugroho', 'Pratama', 'Prasetyo', 'Purnomo', 'Santoso', 'Saputra', 'Setiawan', 'Sihombing', 'Siregar', 'Susanto', 'Wibowo', 'Wijaya'],
  ),
  latin(
    'sw',
    ['Amani', 'Baraka', 'Neema', 'Faraja', 'Tumaini', 'Zawadi', 'Rehema', 'Jabali', 'Kendi', 'Pendo', 'Imani', 'Salama', 'Sifa', 'Tatu', 'Wema', 'Zuri', 'Juma', 'Bakari', 'Hamisi', 'Subira', 'Furaha', 'Lulu', 'Bahati', 'Chiku'],
    ['Jafari', 'Kamau', 'Karanja', 'Kariuki', 'Kilonzo', 'Mambo', 'Mushi', 'Mwita', 'Mutua', 'Mwangi', 'Njoroge', 'Nyambura', 'Ochieng', 'Otieno', 'Wanjiku'],
  ),
  {
    id: 'zh',
    lang: 'zh-Latn',
    dir: 'ltr',
    order: 'either',
    spaced: true,
    given: ['Liang', 'TingZheng', 'Mei', 'Tao', 'Jing', 'Yue', 'Hao', 'AnRan', 'SiYuan', 'MingXuan', 'RuoXi', 'JiaQi', 'WenBo', 'ZhiXia', 'YuHang', 'ZiQing', 'ChenXi', 'MuYang', 'YuTong', 'JiaHe', 'HaoRan', 'ShuYun'],
    family: ['Chen', 'Lin', 'Huang', 'Wu', 'Xu', 'Sun', 'Gao', 'Zheng', 'He', 'Song', 'Tang', 'Han', 'Feng', 'Cao', 'Peng', 'Su', 'Cheng', 'Wang', 'Zhang', 'Zhao'],
    alt: {
      lang: 'zh-Hans',
      dir: 'ltr',
      order: 'family-first',
      spaced: false,
      given: ['小宇', '思远', '明轩', '安然', '子晴', '景行', '若溪', '佳琪', '文博', '知夏', '远航', '清晏', '星河', '书昀', '晨曦', '锦程', '乐天', '沐阳', '语桐', '嘉禾', '梓萱', '浩然'],
      family: ['陈', '林', '黄', '吴', '徐', '孙', '高', '郑', '何', '宋', '唐', '韩', '冯', '曹', '彭', '苏', '程', '王', '张', '赵'],
    },
  },
  {
    id: 'ja',
    lang: 'ja',
    dir: 'ltr',
    order: 'family-first',
    spaced: true,
    given: ['ゆき', 'はる', 'さくら', 'けんた', 'みさき', 'れん', 'あおい', 'ひなた', 'そら', 'ゆうき', 'りく', 'めい', 'なな', 'たいち', 'こうた', 'ゆい'],
    family: [],
    alt: {
      lang: 'ja',
      dir: 'ltr',
      order: 'family-first',
      spaced: true,
      given: ['陽太', '結衣', '美咲', '悠斗', '健太', '翔太', '凛', '蒼', '葵', '湊', '結菜', '莉子', '大翔', '陸', '芽依', '春樹'],
      family: ['佐藤', '鈴木', '高橋', '田中', '伊藤', '渡辺', '山本', '中村', '小林', '加藤', '吉田', '山田', '佐々木', '山口', '松本', '井上'],
    },
  },
  {
    id: 'ko',
    lang: 'ko',
    dir: 'ltr',
    order: 'family-first',
    spaced: false,
    given: ['민수', '지유', '서연', '도윤', '하은', '시우', '지안', '수빈', '예린', '주원', '서율', '유진', '현준', '다은', '민재', '지원', '준호', '수아', '태양', '하린', '채원', '건우', '소연', '동현'],
    family: ['김', '이', '박', '최', '정', '강', '조', '윤', '장', '임', '한', '오', '서', '신', '권', '황'],
  },
  gendered(
    'ru',
    ['Антон', 'Артём', 'Глеб', 'Егор', 'Лев', 'Никита', 'Олег', 'Роман', 'Тимур', 'Денис', 'Вадим', 'Игорь'],
    ['Волков', 'Егоров', 'Зайцев', 'Иванов', 'Козлов', 'Лебедев', 'Морозов', 'Новиков', 'Орлов', 'Павлов', 'Петров', 'Попов', 'Романов', 'Смирнов', 'Соколов', 'Фёдоров'],
    ['Алина', 'Вера', 'Дарья', 'Ирина', 'Кира', 'Мила', 'Полина', 'Светлана', 'Юлия', 'Яна', 'Ксения', 'Ольга'],
    ['Волкова', 'Егорова', 'Зайцева', 'Иванова', 'Козлова', 'Лебедева', 'Морозова', 'Новикова', 'Орлова', 'Павлова', 'Петрова', 'Попова', 'Романова', 'Смирнова', 'Соколова', 'Фёдорова'],
  ),
  {
    id: 'el',
    lang: 'el',
    dir: 'ltr',
    order: 'given-first',
    spaced: true,
    given: ['Άννα', 'Γιώργος', 'Δήμητρα', 'Ελένη', 'Ζωή', 'Θάνος', 'Κατερίνα', 'Κώστας', 'Λευτέρης', 'Μαρίνα', 'Νίκος', 'Όλγα', 'Πέτρος', 'Σοφία', 'Τάσος', 'Φοίβος', 'Χρήστος', 'Αλέξης', 'Βασίλης', 'Γιάννης', 'Δάφνη', 'Έλλη', 'Ιωάννα', 'Μάριος'],
    family: ['Αλεξίου', 'Αντωνίου', 'Βασιλείου', 'Γεωργίου', 'Δημητρίου', 'Ιωάννου', 'Μάνου', 'Νικολάου', 'Πάνου', 'Πέτρου', 'Σπύρου', 'Σταύρου', 'Φώτου', 'Χατζή'],
  },
  {
    id: 'ar',
    lang: 'ar',
    dir: 'rtl',
    order: 'given-first',
    spaced: true,
    given: ['طارق', 'رامي', 'كريم', 'سامي', 'نديم', 'نادية', 'رنا', 'لينا', 'هالة', 'ياسمين', 'سلمى', 'فادي', 'وليد', 'زين', 'تامر', 'مازن', 'داليا', 'أمل', 'ليلى', 'جود', 'باسل', 'عادل', 'سمر', 'هاني'],
    family: ['حداد', 'خوري', 'ناصر', 'منصور', 'سعيد', 'رشيد', 'فرحات', 'شهاب', 'نجم', 'بدوي', 'حلمي', 'غالي', 'كامل', 'شكري', 'فؤاد', 'نبيل'],
  },
  {
    id: 'he',
    lang: 'he',
    dir: 'rtl',
    order: 'given-first',
    spaced: true,
    given: ['אביב', 'גל', 'דור', 'יובל', 'ליאור', 'מור', 'ניר', 'עדי', 'עמית', 'רוני', 'שחר', 'שני', 'טל', 'אור', 'דרור', 'רותם', 'דפנה', 'אילן', 'גיא', 'אופיר', 'איתי', 'מאיה', 'נטע', 'תמר'],
    family: ['גולן', 'שפירא', 'כץ', 'שדה', 'אלון', 'ברגר', 'זוהר', 'טלמור', 'לביא', 'מלמד', 'שקד', 'תמיר', 'אדרי', 'סגל', 'פז', 'רז'],
  },
];

/**
 * Two common names that together are somebody whom many people know. Such a pair
 * shows only the given name.
 */
export const SOMEBODY: ReadonlySet<string> = new Set([
  'Jimmy Carter', 'Tommy Cooper', 'Ben Hill', 'Kate Price', 'Ryan Reed', 'Emily Hughes', 'Sam Shaw', 'Jack Grant',
  'Felix Neumann', 'Paul Breitner', 'Lena Meyer', 'Jonas Hartmann', 'Moritz Wagner', 'Julia Klöckner', 'Laura Dahl',
  'Antoine Dupont', 'Hugo Girard', 'Arthur Leroy', 'Camille Laurent', 'Louis Garnier',
  'Raúl Jiménez', 'Héctor Herrera', 'Adrián Ramos', 'Óscar Romero', 'Carlos Vega', 'Paula Medina', 'Javier Castro', 'Carlos Santos',
  'Thiago Silva', 'Vitor Pereira', 'Marcelo Moreira', 'Fernanda Souza', 'Camila Pereira', 'Leonardo Silva',
  'Marco Rossi', 'Alessio Romano', 'Federica Fontana', 'Filippo Galli', 'Matteo Ferrari', 'Matteo Mancini', 'Marco Esposito',
  'Emil Forsberg', 'Viktor Berg', 'Lars Lind', 'Filip Dahl', 'Emil Holmberg',
  'Piotr Zieliński', 'Jakub Kamiński', 'Szymon Majewski', 'Kamil Król', 'Magda Górska', 'Agata Zielińska',
  'Burak Yılmaz', 'Barış Yıldırım', 'Kaan Yıldırım', 'Berk Yılmaz', 'Burak Özdemir', 'Mert Yıldırım', 'Arda Kurt',
  'Lê Minh', 'Nguyễn Phong', 'Trần Quân', 'Võ Hoa',
  'Kunal Kapoor', 'Varun Sharma', 'Neha Sharma', 'Karan Malhotra', 'Aditi Sharma', 'Pooja Sharma', 'Aditi Rao', 'Karan Patel',
  '김민재', '김지원', '김건우', '김유진', '이준호', '이수빈', '박지원', '박민수', '최민수', '최현준', '이현준', '이시우', '정유진', '장동현', '황수아',
  'Юлия Волкова', 'Роман Павлов', 'Игорь Соколов', 'Денис Лебедев', 'Лев Павлов', 'Светлана Иванова', 'Вера Орлова', 'Ирина Соколова', 'Олег Попов',
]);

export const LANGUAGE_IDS: readonly string[] = NAME_GROUPS.map(({ id }) => id);

/** FNV-1a 32-bit followed by Murmur3 avalanche so even sequential IDs spread evenly across groups. */
function hash(text: string): number {
  let h = 0x811c9dc5;
  for (let at = 0; at < text.length; at++) {
    h ^= text.charCodeAt(at);
    h = Math.imul(h, 0x01000193);
  }
  h ^= h >>> 16;
  h = Math.imul(h, 0x85ebca6b);
  h ^= h >>> 13;
  h = Math.imul(h, 0xc2b2ae35);
  return (h ^ (h >>> 16)) >>> 0;
}

/** Mixes a base hash with a salt into an independent 32-bit value. */
function mix(seed: number, salt: number): number {
  let h = (seed ^ Math.imul(salt + 1, 0x9e3779b1)) >>> 0;
  h ^= h >>> 16;
  h = Math.imul(h, 0x7feb352d);
  h ^= h >>> 15;
  h = Math.imul(h, 0x846ca68b);
  return (h ^ (h >>> 16)) >>> 0;
}

function joinParts(pool: NamePool, given: string, family: string, seed: number): string {
  const sep = pool.spaced ? ' ' : '';
  const isFamilyFirst = pool.order === 'family-first' || (pool.order === 'either' && (mix(seed, 7) & 1) === 1);
  return isFamilyFirst ? `${family}${sep}${given}` : `${given}${sep}${family}`;
}

function candidate(key: string, attempt: number): Nickname {
  const seed = hash(attempt === 0 ? key : `${key}\0${attempt}`);
  const group = NAME_GROUPS[mix(seed, 1) % NAME_GROUPS.length]!;
  // Split weight evenly between primary and alternate script/form (e.g. pinyin vs hanzi, hiragana vs kanji).
  const pool = group.alt && (mix(seed, 2) & 1) === 1 ? group.alt : group;
  const useFemale = Boolean(pool.givenF && pool.familyF && (mix(seed, 3) & 1) === 1);
  const givens = useFemale ? pool.givenF! : pool.given;
  const families = useFemale ? pool.familyF! : pool.family;
  const given = givens[mix(seed, 4) % givens.length]!;
  // Around 45% given-only (always given-only for hiragana solo pool), 55% full name.
  const solo = families.length === 0 || mix(seed, 5) % 100 < 45;
  if (solo) return { text: given, lang: pool.lang, dir: pool.dir };
  const family = families[mix(seed, 6) % families.length]!;
  const both = joinParts(pool, given, family, seed);
  return { text: SOMEBODY.has(both) ? given : both, lang: pool.lang, dir: pool.dir };
}

/** Stable nickname for one conversation ID, ignoring other desks. */
export function nicknameFor(key: string): Nickname {
  return candidate(key, 0);
}

/**
 * Assigns unique nicknames in input order: earlier keys keep their first choice,
 * later collisions walk deterministically to the next candidate.
 */
export function namesFor(keys: string[]): Map<string, Nickname> {
  const assigned = new Map<string, Nickname>();
  const used = new Set<string>();
  for (const key of keys) {
    if (assigned.has(key)) continue;
    let picked: Nickname | null = null;
    for (let attempt = 0; attempt < 20_000; attempt++) {
      const next = candidate(key, attempt);
      const norm = next.text.toLowerCase();
      if (!used.has(norm)) {
        used.add(norm);
        picked = next;
        break;
      }
    }
    if (!picked) {
      const base = candidate(key, 0);
      let suffix = 2;
      while (used.has(`${base.text} ${suffix}`.toLowerCase())) suffix++;
      picked = { ...base, text: `${base.text} ${suffix}` };
      used.add(picked.text.toLowerCase());
    }
    assigned.set(key, picked);
  }
  return assigned;
}
