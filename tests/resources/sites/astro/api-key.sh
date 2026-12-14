ENDPOINT="$APPWRITE_SITE_API_ENDPOINT/users"
PROJECT_ID="$APPWRITE_SITE_PROJECT_ID"
API_KEY="$APPWRITE_SITE_API_KEY"

apk add curl

echo "KEY_FOR_TESTS=$API_KEY"
# The claims alone, so the test can check the key's scopes once the key itself is masked
echo "KEY_CLAIMS_FOR_TESTS=$(echo "$API_KEY" | cut -d. -f2)"
echo "SECRET_FOR_TESTS=$SECRET_FOR_TESTS"

curl -v -X GET $ENDPOINT -H "x-appwrite-project: $PROJECT_ID" -H "x-appwrite-key: $API_KEY"
