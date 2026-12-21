// Provider catalog for the account form: each type's standard settings, as its own console asks.
// Region lists: AWS from botocore data/endpoints.json (aws partition), OCI commercial (oc1)
// regions from oci-python-sdk regions_definitions.py, both read 19 December 2026. Keys are never
// asked here: they come from the environment under names derived from the endpoint name.
export const AWS_REGIONS = [["af-south-1", "Africa (Cape Town)"], ["ap-east-1", "Asia Pacific (Hong Kong)"], ["ap-east-2", "Asia Pacific (Taipei)"], ["ap-northeast-1", "Asia Pacific (Tokyo)"], ["ap-northeast-2", "Asia Pacific (Seoul)"], ["ap-northeast-3", "Asia Pacific (Osaka)"], ["ap-south-1", "Asia Pacific (Mumbai)"], ["ap-south-2", "Asia Pacific (Hyderabad)"], ["ap-southeast-1", "Asia Pacific (Singapore)"], ["ap-southeast-2", "Asia Pacific (Sydney)"], ["ap-southeast-3", "Asia Pacific (Jakarta)"], ["ap-southeast-4", "Asia Pacific (Melbourne)"], ["ap-southeast-5", "Asia Pacific (Malaysia)"], ["ap-southeast-6", "Asia Pacific (New Zealand)"], ["ap-southeast-7", "Asia Pacific (Thailand)"], ["ca-central-1", "Canada (Central)"], ["ca-west-1", "Canada West (Calgary)"], ["eu-central-1", "Europe (Frankfurt)"], ["eu-central-2", "Europe (Zurich)"], ["eu-north-1", "Europe (Stockholm)"], ["eu-south-1", "Europe (Milan)"], ["eu-south-2", "Europe (Spain)"], ["eu-west-1", "Europe (Ireland)"], ["eu-west-2", "Europe (London)"], ["eu-west-3", "Europe (Paris)"], ["il-central-1", "Israel (Tel Aviv)"], ["me-central-1", "Middle East (UAE)"], ["me-south-1", "Middle East (Bahrain)"], ["mx-central-1", "Mexico (Central)"], ["sa-east-1", "South America (Sao Paulo)"], ["sa-west-1", "South America (Chile)"], ["us-east-1", "US East (N. Virginia)"], ["us-east-2", "US East (Ohio)"], ["us-west-1", "US West (N. California)"], ["us-west-2", "US West (Oregon)"]];
export const OCI_REGIONS = ["af-casablanca-1", "af-johannesburg-1", "ap-batam-1", "ap-chuncheon-1", "ap-delhi-1", "ap-hyderabad-1", "ap-kulai-2", "ap-melbourne-1", "ap-mumbai-1", "ap-osaka-1", "ap-seoul-1", "ap-singapore-1", "ap-singapore-2", "ap-sydney-1", "ap-tokyo-1", "ca-montreal-1", "ca-toronto-1", "eu-amsterdam-1", "eu-frankfurt-1", "eu-madrid-1", "eu-madrid-3", "eu-marseille-1", "eu-milan-1", "eu-paris-1", "eu-stockholm-1", "eu-turin-1", "eu-zurich-1", "il-jerusalem-1", "me-abudhabi-1", "me-dubai-1", "me-jeddah-1", "me-riyadh-1", "mx-monterrey-1", "mx-queretaro-1", "sa-bogota-1", "sa-santiago-1", "sa-saopaulo-1", "sa-valparaiso-1", "sa-vinhedo-1", "uk-cardiff-1", "uk-london-1", "us-ashburn-1", "us-chicago-1", "us-phoenix-1", "us-saltlake-2", "us-sanjose-1"];
export const AWS_CLASSES = ["STANDARD", "STANDARD_IA", "ONEZONE_IA", "INTELLIGENT_TIERING", "GLACIER_IR"];
export const R2_CLASSES = ["STANDARD", "STANDARD_IA"];
// Google Cloud Storage classes (all read back at once; colder ones charge per GiB read).
export const GCS_CLASSES = ["STANDARD", "NEARLINE", "COLDLINE", "ARCHIVE"];

/** Account types, in the order people expect. `soon` ones are shown but can't be picked yet. */
export const TYPES = [
  ["google", "Google Drive"],
  ["aws", "Amazon S3"],
  ["r2", "Cloudflare R2"],
  ["oci", "Oracle Cloud Object Storage"],
  ["gcs", "Google Cloud Storage"],
  ["azure", "Azure Blob Storage"],
  ["other", "Other S3-compatible (MinIO, Wasabi, Backblaze B2…)"],
  ["local", "Folder on this computer"],
];
export const typeName = id => TYPES.find(t => t[0] === id)?.[1] ?? id;

/** The variable names that must hold an endpoint's secrets (same rule as the engine). */
export const keyVars = (name, kind = "s3", sas = false) => {
  const n = name.toUpperCase().replaceAll("-", "_");
  if (kind === "gcs") return [`SWYTCHDRIVE_${n}_GCS_CREDENTIALS`];
  if (kind === "azure") return [`SWYTCHDRIVE_${n}_AZURE_${sas ? "SAS_TOKEN" : "ACCOUNT_KEY"}`];
  return [`SWYTCHDRIVE_${n}_ACCESS_KEY_ID`, `SWYTCHDRIVE_${n}_SECRET_ACCESS_KEY`];
};
