// Copy to your own project's supabase/functions/segevops-metrics/index.ts.
import { createClient } from "npm:@supabase/supabase-js@2";
const digest = async (s: string) => new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(s)));
const reply = (status: number, body: unknown) => Response.json(body, { status, headers: {"Cache-Control":"no-store"} });
Deno.serve(async (req) => {
 if (req.method !== "GET") return reply(405,{error:"Method not allowed"});
 const expected=Deno.env.get("SEGEVOPS_REPORTING_TOKEN")??"";
 const supplied=req.headers.get("X-SegevOps-Token")??"";
 if (!/^[a-fA-F0-9]{64}$/.test(expected)||! /^[a-fA-F0-9]{64}$/.test(supplied)) return reply(401,{error:"Unauthorized"});
 const a=await digest(expected),b=await digest(supplied);
 let difference=0;for(let i=0;i<a.length;i++)difference|=a[i]^b[i];
 if(difference!==0)return reply(401,{error:"Unauthorized"});
 try {
  const db=createClient(Deno.env.get("SUPABASE_URL")!,Deno.env.get("SUPABASE_SERVICE_ROLE_KEY")!,{auth:{persistSession:false,autoRefreshToken:false}});
  const {data,error}=await db.rpc("segevops_aggregate_counts");
  if(error||!data||typeof data.registered_users!=="number")return reply(503,{error:"Reporting unavailable"});
  return reply(200,{version:1,as_of:data.as_of,registered_users:data.registered_users,paid_users:data.paid_users??null});
 }catch{return reply(503,{error:"Reporting unavailable"});}
});
