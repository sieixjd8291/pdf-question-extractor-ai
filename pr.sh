#!/bin/bash
printf "Token: " && read -r T
printf "URL: " && read -r U_IN
C="${U_IN%/}"; C="${C%.git}"
U=$(echo "$C" | cut -d"/" -f4)
R=$(echo "$C" | cut -d"/" -f5)
B=$(echo "$C" | cut -d"/" -f7-)
P="https://"; G="github.com"
[ -z "$B" ] && B=$(curl -s -H "Authorization: Bearer $T" "${P}api.${G}/repos/${U}/${R}" | grep -o "\"default_branch\": *\"[^\"]*\"" | cut -d"\"" -f4)
B="${B:-main}"; BR="v0-$(date +%s)"
echo "Repo: $U/$R | Branch: $B"
git init -q && git config user.name "$U" && git config user.email "$U@users.noreply.github.com"
printf "\ntarget/\ndist/\nnode_modules/\n.next/\n.env*\n" >> .gitignore
git remote remove origin 2>/dev/null || true
git remote add origin "${P}${T}@${G}/${U}/${R}.git"
git fetch -q origin "$B" && git reset --soft -q "origin/$B" && git checkout -q -B "$BR"
git add . && git commit -q -m "Update from v0" && git push -q -u origin "$BR"
PR=$(curl -s -X POST -H "Authorization: Bearer $T" "${P}api.${G}/repos/${U}/${R}/pulls" -d "{\"title\":\"Update from v0\",\"head\":\"$BR\",\"base\":\"$B\"}")
NUM=$(echo "$PR" | grep -o "\"number\": *[0-9]*" | head -n1 | tr -dc "0-9")
echo "PR #$NUM -> ${P}${G}/${U}/${R}/pull/${NUM}"
sleep 2 && curl -s -X PUT -H "Authorization: Bearer $T" "${P}api.${G}/repos/${U}/${R}/pulls/${NUM}/merge" -d "{\"merge_method\":\"squash\"}" | grep -o "\"merged\": *true" && git push -q origin --delete "$BR"
git remote set-url origin "${P}${G}/${U}/${R}.git"
