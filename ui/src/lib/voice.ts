/** What the user reads aloud while recording their reference voice (labels live in i18n). */
export const ENROLL_SCRIPTS: Record<"en" | "id", string> = {
  en:
    "Good morning everyone, and thank you for joining today's meeting. " +
    "I would like to walk you through our project progress, and then we can discuss the next steps together.",
  id:
    "Selamat pagi semuanya, terima kasih sudah meluangkan waktu untuk rapat hari ini. " +
    "Saya akan menjelaskan perkembangan proyek kita, lalu kita diskusikan langkah berikutnya bersama-sama.",
};

/** Sample sentence for "Hear a sample", in the language participants hear. */
export const TEST_TEXT: Record<"id" | "en" | "ja", string> = {
  ja: "承知いたしました。明日の朝、資料をお送りいたします。",
  en: "Sure, I will send you the documents tomorrow morning.",
  id: "Baik, saya kirim dokumennya besok pagi.",
};

export const MIN_RECORDING_SECS = 8;
export const MAX_RECORDING_SECS = 30;
