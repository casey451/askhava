L=pl_$(basename $5 .mp4)
ffmpeg -y -v error -i $1 -vf scale=$3:flags=lanczos -c:v libx264 -preset slow -b:v $4k -pass 1 -passlogfile $L -an -f null - && ffmpeg -y -v error -i $1 -i $2 -vf scale=$3:flags=lanczos -c:v libx264 -preset slow -b:v $4k -maxrate $(( $4*3 ))k -bufsize $(( $4*4 ))k -pass 2 -passlogfile $L -pix_fmt yuv420p -c:a aac -b:a 80k -shortest -movflags +faststart $5
