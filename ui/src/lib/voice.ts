export interface EnrollScript {
  label: string;
  text: string;
  hint: string;
}

/** What the user reads aloud while recording their reference voice. */
export const ENROLL_SCRIPTS: Record<"en" | "id", EnrollScript> = {
  en: {
    label: "Inggris (disarankan)",
    hint: "Model clone paling akurat dengan rekaman bahasa Inggris.",
    text:
      "Good morning everyone, and thank you for joining today's meeting. " +
      "I would like to walk you through our project progress, and then we can discuss the next steps together.",
  },
  id: {
    label: "Indonesia",
    hint: "Boleh dipakai, tapi kemiripan suara bisa sedikit berkurang.",
    text:
      "Selamat pagi semuanya, terima kasih sudah meluangkan waktu untuk rapat hari ini. " +
      "Saya akan menjelaskan perkembangan proyek kita, lalu kita diskusikan langkah berikutnya bersama-sama.",
  },
};

export function formatSeconds(secs: number): string {
  const s = Math.floor(secs);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}
