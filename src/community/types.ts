// B93. Protected messages have no content in the management response.
export type CommunityMessage = {
  id: number; created: string; topic: string; private: boolean; guestbook: boolean;
  content: { name: string; message: string; parent_id: number | null; provider: string | null } | null;
};
export type Account = { provider:string; subject:string; name:string; total:number; blocked:boolean };
export type CommunityReport = { messages: CommunityMessage[]; accounts: Account[] };
export type CommunityAction =
  | { kind:"list" }
  | { kind:"delete"; id:number }
  | { kind:"block" | "unblock"; provider:string; subject:string }
  | { kind:"purge"; provider:string; subject:string; confirm:true };
