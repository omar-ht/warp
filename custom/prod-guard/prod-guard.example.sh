# shellcheck shell=bash disable=SC2034
# Settings for the terraform-guard script and the AWS prompt chip. Copy
# this file to ~/.config/warp-fork/prod-guard.sh and change the values. The
# values here are the defaults, except AWS_ACCOUNT_NAMES.

# A folder or a -var-file= path that matches this extended regular
# expression is prod. The matched name (for example "prod") is the word that
# you must type to go on.
PROD_PATH_PATTERN='(^|/)(prod|production)(/|$)'

# A terraform workspace that matches this extended regular expression is
# prod.
PROD_WORKSPACE_PATTERN='^(prod|production)$'

# The warp-aws-chip script (the "AWS Profile" prompt chip) also reads this
# file. It uses PROD_PATH_PATTERN for the current folder, and these values.

# A profile name that matches this extended regular expression is prod.
AWS_PROD_PROFILE_PATTERN='(^|[-_.])(prod|production)($|[-_.])'

# Account IDs that are prod, separated by spaces.
AWS_PROD_ACCOUNTS=""

# Names for account IDs, as "ID=name" pairs separated by spaces. The chip
# shows the name in place of the ID.
AWS_ACCOUNT_NAMES="123456789012=main"

# How long the account from "aws sts get-caller-identity" stays in the cache.
# ACCOUNT_CACHE_TTL_SECONDS=43200
