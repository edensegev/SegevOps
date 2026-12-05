-- Run in YOUR selected Supabase project only after review.
-- Counts all non-anonymous Auth accounts; not active users, signups or customer profiles.
-- Paid-user logic is app-specific and intentionally unavailable until implemented.
BEGIN;
CREATE OR REPLACE FUNCTION public.segevops_aggregate_counts()
RETURNS jsonb
LANGUAGE sql
SECURITY DEFINER
SET search_path = ''
AS $$
 SELECT jsonb_build_object(
  'version', 1,
  'as_of', now(),
  'registered_users', (SELECT count(*) FROM auth.users WHERE NOT coalesce(is_anonymous,false)),
  'paid_users', NULL
 );
$$;
REVOKE ALL ON FUNCTION public.segevops_aggregate_counts() FROM PUBLIC, anon, authenticated;
GRANT EXECUTE ON FUNCTION public.segevops_aggregate_counts() TO service_role;
COMMIT;
-- Replace NULL only with an audited count of distinct entitled, paying registered users
-- using YOUR application's billing schema and agreed active entitlement definition.
